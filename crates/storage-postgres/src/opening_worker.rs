use crate::{
    PgStore, db_error, opening,
    ordering::{Tx, now},
};
use orbit_application::*;
use uuid::Uuid;

pub(super) async fn command_id(tx: &mut Tx<'_>) -> Result<Uuid, StoreError> {
    let at = now(tx).await?;
    Ok(uuid::Builder::from_unix_timestamp_millis(at as u64, &rand::random()).into_uuid())
}

impl PgStore {
    pub async fn pending_openings(&self) -> Result<Vec<(Uuid, Uuid)>, StoreError> {
        sqlx::query_as(
            "SELECT o.universe,o.epoch FROM s001_opening o JOIN universes u ON (u.id,u.epoch)=(o.universe,o.epoch)
            LEFT JOIN s001_opening_discoveries d ON (d.universe,d.epoch)=(o.universe,o.epoch)
            WHERE (d.source_id IS NOT NULL AND d.radio_command IS NULL)
            OR (d.source_id IS NULL AND o.dawn_ms<=s001_opening_now(o.rehearsal_ms))",
        )
        .fetch_all(self.worker_pool()?)
        .await
        .map_err(db_error)
    }

    pub async fn opening_tick(&self, u: Uuid, e: Uuid) -> Result<(), StoreError> {
        let mut tx = self.begin_tx(self.worker_pool()?).await?;
        opening::record(&mut tx, u, e, None).await?;
        tx.commit().await.map_err(db_error)?;
        let mut tx = self.begin_tx(self.worker_pool()?).await?;
        let identity: Option<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT m.account,a.player FROM s001_opening_discoveries d
            JOIN universes w ON (w.id,w.epoch)=(d.universe,d.epoch)
            JOIN s001_opening_actors a ON (a.universe,a.epoch)=(d.universe,d.epoch)
            JOIN universe_memberships m ON (m.universe,m.player)=(a.universe,a.player)
            WHERE (d.universe,d.epoch)=($1,$2) AND a.role='tern' AND d.radio_command IS NULL
              AND s001_opening_beat($1,$2) IS NOT NULL FOR UPDATE OF d",
        )
        .bind(u)
        .bind(e)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?;
        if let Some((account, player)) = identity {
            let binding = Binding {
                account: AccountId(account),
                player: PlayerId(player),
                epoch: Epoch(e),
                universe: UniverseId(u),
            };
            let id = command_id(&mut tx).await?;
            let action = ChatAction::Send {
                room: ChatRoom::Global,
                body: "Two quick red flashes, then one. I’m seeing it on both edges of the hole. Anyone else?".into(),
            };
            let request = ChatCommandRequest {
                context: QueryContext {
                    binding,
                    request_id: id,
                },
                command_id: id,
                action,
            };
            self.commit_chat_in(&mut tx, request).await?;
            sqlx::query(
                "UPDATE s001_opening_discoveries SET radio_command=$3 WHERE (universe,epoch)=($1,$2)",
            )
            .bind(u)
            .bind(e)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        }
        tx.commit().await.map_err(db_error)
    }
}
