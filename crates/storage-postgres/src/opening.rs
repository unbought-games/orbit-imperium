//! S001 campaign state is empty until an operator arms a specific universe and epoch.
use crate::{PgStore, binding, db_error, ordering::Tx};
use orbit_application::*;
use uuid::Uuid;

pub(super) async fn status(tx: &mut Tx<'_>, u: Uuid, e: Uuid) -> Result<OpeningStatus, StoreError> {
    let (beat, source, player, at): (Option<String>, Option<Uuid>, Option<Uuid>, Option<i64>) =
        sqlx::query_as(
            "SELECT gate.beat, d.source_id, d.player, d.at_ms
            FROM (SELECT s001_opening_beat($1,$2) AS beat) gate
            LEFT JOIN s001_opening_discoveries d ON gate.beat IS NOT NULL AND (d.universe,d.epoch)=($1,$2)",
        )
        .bind(u)
        .bind(e)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(OpeningStatus {
        beat,
        discovery: source.zip(at).map(|(source_id, at_ms)| OpeningDiscovery {
            source_id,
            at_ms,
            player: player.map(PlayerId),
        }),
    })
}

pub(super) async fn record(
    tx: &mut Tx<'_>,
    u: Uuid,
    e: Uuid,
    player: Option<Uuid>,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO s001_opening_discoveries(universe,epoch,player,at_ms)
        SELECT universe, epoch,
               CASE WHEN s001_opening_now(rehearsal_ms)<dawn_ms THEN $3::uuid END,
               least(dawn_ms,s001_opening_now(rehearsal_ms))
        FROM s001_opening
        WHERE (universe,epoch)=($1,$2) AND s001_opening_beat($1,$2) IS NOT NULL
        AND (($3::uuid IS NULL AND dawn_ms <= s001_opening_now(rehearsal_ms)) OR
             ($3 IS NOT NULL AND NOT EXISTS (SELECT FROM bot_participation WHERE universe=$1 AND player=$3)
              AND NOT EXISTS (SELECT FROM s001_opening_actors WHERE universe=$1 AND epoch=$2 AND player=$3)))
        ON CONFLICT (universe,epoch) DO NOTHING",
    )
    .bind(u)
    .bind(e)
    .bind(player)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}

impl PgStore {
    pub(crate) async fn visit_opening(
        &self,
        b: Binding,
        discover: bool,
    ) -> Result<OpeningStatus, StoreError> {
        let pool = if discover {
            self.admission_pool()?
        } else {
            self.read_pool()?
        };
        let mut tx = self.begin_tx(pool).await?;
        binding::check_read(&mut tx, b).await?;
        if discover {
            binding::require_gameplay(&mut tx, b.universe, b.player).await?;
            record(&mut tx, b.universe.0, b.epoch.0, Some(b.player.0)).await?;
        }
        let result = status(&mut tx, b.universe.0, b.epoch.0).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(result)
    }
}
