//! Durable chat history. All social writes use the same universe/epoch lock
//! so a send, a membership change, and a block have an unambiguous order.
use crate::{PgStore, db_error, ordering::Tx, social};
use orbit_application::*;
use sqlx::Row;
use uuid::Uuid;

mod commands;
mod rooms;

fn alliance_key(alliance: Uuid) -> String {
    format!("alliance:{alliance}")
}
fn direct_key(one: Uuid, other: Uuid) -> String {
    format!("direct:{}:{}", one.min(other), one.max(other))
}

/// Only a change signal is retained on the delivery stream. Even a delayed SSE
/// replay cannot disclose a message after a block, kick, or room shutdown.
pub(crate) async fn notify(
    tx: &mut Tx<'_>,
    universe: UniverseId,
    epoch: Epoch,
    recipients: &[Uuid],
) -> Result<(), StoreError> {
    if recipients.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO game_update_heads(universe,epoch,player)
         SELECT $1,$2,p FROM unnest($3::uuid[]) p ORDER BY p ON CONFLICT DO NOTHING",
    )
    .bind(universe.0)
    .bind(epoch.0)
    .bind(recipients)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    // Other writers also lock heads in player order. A materialized lock pass
    // avoids conflicting lock orders from an unordered batch UPDATE.
    sqlx::query(
        "WITH locked AS MATERIALIZED (
             SELECT player FROM game_update_heads
             WHERE universe=$1 AND epoch=$2 AND player=ANY($3)
             ORDER BY player FOR UPDATE
         ), advanced AS (
             UPDATE game_update_heads h SET position=h.position+1 FROM locked
             WHERE h.universe=$1 AND h.epoch=$2 AND h.player=locked.player
             RETURNING h.player,h.position
         ), written AS (
             INSERT INTO game_updates(universe,epoch,player,position,input_id,kind,minimum_revision,chat_only)
             SELECT $1,$2,a.player,a.position,$4,'invalidate',COALESCE(v.revision,0),true FROM advanced a
             LEFT JOIN viewer_heads v ON v.universe=$1 AND v.player=a.player
             RETURNING player
         ) SELECT pg_notify('orbit_game_updates', $1::uuid::text||'.'||$2::uuid::text||'.'||player::text)
           FROM written"
    )
        .bind(universe.0)
        .bind(epoch.0)
        .bind(recipients)
        .bind(Uuid::new_v4())
        .execute(&mut **tx)
        .await.map_err(db_error)?;
    Ok(())
}

impl PgStore {
    pub async fn set_global_chat_enabled(
        &self,
        universe: UniverseId,
        enabled: bool,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let (epoch, previous): (Uuid, bool) = sqlx::query_as(
            "SELECT epoch,global_chat_enabled FROM universes WHERE id=$1 FOR UPDATE",
        )
        .bind(universe.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::NotFound)?;
        if previous != enabled {
            sqlx::query("UPDATE universes SET global_chat_enabled=$2 WHERE id=$1")
                .bind(universe.0)
                .bind(enabled)
                .execute(&mut *tx)
                .await
                .map_err(db_error)?;
            let viewers: Vec<Uuid> = sqlx::query_scalar(
                "SELECT player FROM universe_memberships WHERE universe=$1 ORDER BY player",
            )
            .bind(universe.0)
            .fetch_all(&mut *tx)
            .await
            .map_err(db_error)?;
            notify(&mut tx, universe, Epoch(epoch), &viewers).await?;
        }
        tx.commit().await.map_err(db_error)
    }
}
