//! Transactional delivery obligations reference receipts; they never copy game views.
use crate::{ordering::*, *};
use orbit_application::*;
use orbit_engine::*;
use sqlx::Row;
use std::collections::BTreeSet;

fn prefix(b: Binding) -> String {
    format!(
        "{}:{}:{}:",
        b.universe.0.simple(),
        b.epoch.0.simple(),
        b.player.0.simple()
    )
}
fn cursor(b: Binding, position: i64) -> String {
    format!("{}{position}", prefix(b))
}
fn position(b: Binding, text: &str) -> Option<i64> {
    if text.len() > 160 {
        return None;
    }
    let value = text.strip_prefix(&prefix(b))?;
    let position = value.parse::<i64>().ok()?;
    (position >= 0 && position.to_string() == value).then_some(position)
}
fn reset(b: Binding, head: i64) -> UpdatePage {
    UpdatePage {
        items: vec![GameUpdate {
            binding: b,
            cursor: Some(cursor(b, head)),
            event: StreamEvent::Reset,
        }],
        has_more: false,
    }
}
impl UpdateStore for PgStore {
    fn watch_updates(&self, binding: Binding) -> Result<Box<dyn UpdateWatcher>, StoreError> {
        Ok(self.update_hub.subscribe(binding))
    }
    async fn read_updates(
        &self,
        b: Binding,
        after: Option<&str>,
        limit: u32,
    ) -> Result<UpdatePage, StoreError> {
        if !(1..=128).contains(&limit) {
            return Err(StoreError::Conflict);
        }
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        // Read the membership, epoch and recipient head in the same snapshot as
        // the page. An idle cursor needs no history or receipt lookup.
        let row = sqlx::query(
            "SELECT u.epoch, m.player, COALESCE(h.position, 0::bigint) AS position, COALESCE(h.retired_through, 0::bigint) AS retired_through
             FROM universes u
             JOIN universe_memberships m ON m.universe=u.id AND m.account=$2
             LEFT JOIN game_update_heads h ON h.universe=u.id AND h.epoch=u.epoch AND h.player=m.player
             WHERE u.id=$1",
        )
        .bind(b.universe.0)
        .bind(b.account.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::NotFound)?;
        if row.try_get::<uuid::Uuid, _>("epoch").map_err(db_error)? != b.epoch.0 {
            return Err(StoreError::EpochChanged);
        }
        if row.try_get::<uuid::Uuid, _>("player").map_err(db_error)? != b.player.0 {
            return Err(StoreError::NotFound);
        }
        let head: i64 = row.try_get("position").map_err(db_error)?;
        let retired_through: i64 = row.try_get("retired_through").map_err(db_error)?;
        let Some(after) = after
            .and_then(|value| position(b, value))
            .filter(|value| (retired_through..=head).contains(value))
        else {
            return Ok(reset(b, head));
        };
        if after == head {
            return Ok(UpdatePage {
                items: Vec::new(),
                has_more: false,
            });
        }
        let mut rows=sqlx::query("SELECT d.position,d.kind,d.chat_only,d.minimum_revision,(d.kind='outcome' AND c.input_id IS NULL) AS missing_receipt,greatest(0,floor(extract(epoch FROM (clock_timestamp()-d.created_at))*1000000))::bigint AS delivery_us,c.receipt,c.input->>'protocol' AS protocol FROM game_updates d LEFT JOIN commands c ON d.kind='outcome' AND c.universe=d.universe AND c.epoch=d.epoch AND c.actor=d.player AND c.input_id=d.input_id WHERE d.universe=$1 AND d.epoch=$2 AND d.player=$3 AND d.position>$4 ORDER BY d.position LIMIT $5")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(after).bind(i64::from(limit)+1).fetch_all(&mut *tx).await.map_err(db_error)?;
        // This also detects interior/tail holes left by pre-floor workers, and
        // a missing outcome receipt. Validate before coalescing invalidations.
        let expected = (head - after).min(i64::from(limit) + 1);
        if rows.len() as i64 != expected {
            return Ok(reset(b, head));
        }
        for (offset, row) in rows.iter().enumerate() {
            if row.try_get::<i64, _>("position").map_err(db_error)? != after + offset as i64 + 1
                || row
                    .try_get::<bool, _>("missing_receipt")
                    .map_err(db_error)?
            {
                return Ok(reset(b, head));
            }
        }
        let has_more = rows.len() > limit as usize;
        rows.truncate(limit as usize);
        let mut items = Vec::new();
        for row in rows {
            self.observer.duration(
                RuntimeStage::Delivery,
                std::time::Duration::from_micros(
                    row.try_get::<i64, _>("delivery_us").map_err(db_error)? as u64,
                ),
            );
            let event = match row.try_get::<String, _>("kind").map_err(db_error)?.as_str() {
                "outcome" => {
                    let receipt: Receipt = decode(row.try_get("receipt").map_err(db_error)?)?;
                    let mut receipt = BoundReceipt::new(b, receipt);
                    receipt.protocol = row
                        .try_get::<String, _>("protocol")
                        .map_err(db_error)?
                        .parse()
                        .map_err(|_| StoreError::CorruptData)?;
                    StreamEvent::Outcome { receipt }
                }
                "invalidate" if row.try_get::<bool, _>("chat_only").map_err(db_error)? => {
                    StreamEvent::ChatChanged
                }
                "invalidate" => StreamEvent::Invalidate {
                    minimum_viewer_revision: row
                        .try_get::<i64, _>("minimum_revision")
                        .map_err(db_error)?
                        .to_string(),
                },
                _ => return Err(StoreError::CorruptData),
            };
            items.push(GameUpdate {
                binding: b,
                cursor: Some(cursor(b, row.try_get("position").map_err(db_error)?)),
                event,
            });
        }
        // Keep all outcomes and the last invalidation. Its revision covers prior
        // invalidations in this recipient's ordered publication stream.
        let last = items
            .iter()
            .rposition(|item| matches!(item.event, StreamEvent::Invalidate { .. }));
        let items = items
            .into_iter()
            .enumerate()
            .filter_map(|(i, item)| {
                (!matches!(item.event, StreamEvent::Invalidate { .. }) || Some(i) == last)
                    .then_some(item)
            })
            .collect();
        tx.commit().await.map_err(db_error)?;
        Ok(UpdatePage { items, has_more })
    }
}
pub(crate) async fn append_updates(
    tx: &mut Tx<'_>,
    input: &OrderedInput,
    receipt: Option<&Receipt>,
    viewers: &BTreeSet<PlayerId>,
) -> Result<(), StoreError> {
    let mut recipients = viewers.clone();
    if let (Actor::Player(player), Some(_)) = (input.actor, receipt) {
        recipients.insert(player);
    }
    for player in recipients {
        sqlx::query("INSERT INTO game_update_heads(universe,epoch,player) VALUES($1,$2,$3) ON CONFLICT DO NOTHING")
            .bind(input.universe.0).bind(input.epoch.0).bind(player.0).execute(&mut **tx).await.map_err(db_error)?;
        let position:i64=sqlx::query_scalar("SELECT position FROM game_update_heads WHERE universe=$1 AND epoch=$2 AND player=$3 FOR UPDATE")
            .bind(input.universe.0).bind(input.epoch.0).bind(player.0).fetch_one(&mut **tx).await.map_err(db_error)?;
        // After locking the head, a new statement sees publications from the
        // previous holder. Allocate contiguous positions only to missing kinds.
        let outcome = receipt.is_some() && input.actor == Actor::Player(player);
        sqlx::query(
            "WITH requested(kind,ordinal) AS (
                SELECT 'outcome',1 WHERE $5 UNION ALL SELECT 'invalidate',2 WHERE $6
             ), fresh AS (
                SELECT kind, $7::bigint + row_number() OVER (ORDER BY ordinal) AS position
                FROM requested k WHERE NOT EXISTS (
                    SELECT 1 FROM game_updates d WHERE d.universe=$1 AND d.epoch=$2
                    AND d.player=$3 AND d.input_id=$4 AND d.kind=k.kind)
             ), inserted AS (
                INSERT INTO game_updates(universe,epoch,player,position,input_id,kind,minimum_revision)
                SELECT $1,$2,$3,position,$4,kind,CASE WHEN kind='invalidate' THEN
                    COALESCE((SELECT revision FROM viewer_heads WHERE universe=$1 AND player=$3),-1)
                END FROM fresh RETURNING position
             ), advanced AS (
                UPDATE game_update_heads SET position=(SELECT max(position) FROM inserted)
                WHERE universe=$1 AND epoch=$2 AND player=$3 AND EXISTS(SELECT 1 FROM inserted)
                RETURNING position
             ) SELECT pg_notify('orbit_game_updates',$8) FROM advanced",
        )
        .bind(input.universe.0)
        .bind(input.epoch.0)
        .bind(player.0)
        .bind(input.id.0)
        .bind(outcome)
        .bind(viewers.contains(&player))
        .bind(position)
        .bind(format!("{}.{}.{}", input.universe, input.epoch, player))
        .execute(&mut **tx).await.map_err(db_error)?;
    }
    Ok(())
}
/// Sharing is outside the command stream, but other tabs still need the new
/// report header. Publish the same durable invalidation used by game commands.
pub(crate) async fn append_report_share_update(
    tx: &mut Tx<'_>,
    b: Binding,
    revision: i64,
) -> Result<(), StoreError> {
    append_view_invalidation(tx, b.universe, b.epoch, b.player, revision).await
}
/// Advance the viewer revision and wake each recipient inside the source transaction.
pub(crate) async fn invalidate_viewer(
    tx: &mut Tx<'_>,
    universe: UniverseId,
    epoch: Epoch,
    player: PlayerId,
) -> Result<(), StoreError> {
    if invalidate_existing_viewer(tx, universe, epoch, player).await? {
        Ok(())
    } else {
        Err(StoreError::CorruptData)
    }
}

/// A newsroom notice is already durable. Wake its reader when a viewer
/// revision exists, without making other players' newspapers depend on it.
pub(crate) async fn invalidate_existing_viewer(
    tx: &mut Tx<'_>,
    universe: UniverseId,
    epoch: Epoch,
    player: PlayerId,
) -> Result<bool, StoreError> {
    let revision = sqlx::query_scalar(
        "UPDATE viewer_heads SET revision=revision+1 WHERE universe=$1 AND player=$2 RETURNING revision",
    ).bind(universe.0).bind(player.0).fetch_optional(&mut **tx).await.map_err(db_error)?;
    if let Some(revision) = revision {
        append_view_invalidation(tx, universe, epoch, player, revision).await?;
        return Ok(true);
    }
    Ok(false)
}
/// Publish a source change outside the gameplay command stream to every tab.
pub(crate) async fn append_view_invalidation(
    tx: &mut Tx<'_>,
    universe: UniverseId,
    epoch: Epoch,
    player: PlayerId,
    revision: i64,
) -> Result<(), StoreError> {
    sqlx::query("INSERT INTO game_update_heads(universe,epoch,player) VALUES($1,$2,$3) ON CONFLICT DO NOTHING")
        .bind(universe.0).bind(epoch.0).bind(player.0).execute(&mut **tx).await.map_err(db_error)?;
    sqlx::query("WITH published AS (UPDATE game_update_heads SET position=position+1 WHERE universe=$1 AND epoch=$2 AND player=$3 RETURNING position) INSERT INTO game_updates(universe,epoch,player,position,input_id,kind,minimum_revision) SELECT $1,$2,$3,position,$4,'invalidate',$5 FROM published")
        .bind(universe.0).bind(epoch.0).bind(player.0).bind(uuid::Uuid::new_v4()).bind(revision).execute(&mut **tx).await.map_err(db_error)?;
    sqlx::query("SELECT pg_notify('orbit_game_updates',$1)")
        .bind(format!("{}.{}.{}", universe, epoch, player))
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(())
}
pub(crate) async fn append_configuration_updates(
    tx: &mut Tx<'_>,
    u: UniverseId,
    epoch: Epoch,
    revision: i64,
) -> Result<(), StoreError> {
    let input_id = derived_id(InputId(u.0), &format!("rules:{revision}"));
    sqlx::query("INSERT INTO game_update_heads(universe,epoch,player) SELECT universe,$2,player FROM viewer_heads WHERE universe=$1 ON CONFLICT DO NOTHING")
        .bind(u.0).bind(epoch.0).execute(&mut **tx).await.map_err(db_error)?;
    sqlx::query("WITH published AS (UPDATE game_update_heads SET position=position+1 WHERE universe=$1 AND epoch=$2 RETURNING player,position) INSERT INTO game_updates(universe,epoch,player,position,input_id,kind,minimum_revision) SELECT $1,$2,p.player,p.position,$3,'invalidate',v.revision FROM published p JOIN viewer_heads v ON v.universe=$1 AND v.player=p.player")
        .bind(u.0).bind(epoch.0).bind(input_id).execute(&mut **tx).await.map_err(db_error)?;
    sqlx::query("SELECT pg_notify('orbit_game_updates',$1)")
        .bind(format!("{u}.{epoch}.*"))
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(())
}
impl PgStore {
    /// Publish the greatest retired position and delete its delivery rows in
    /// the same transaction. Readers take a repeatable-read snapshot of both.
    pub async fn prune_game_updates(&self) -> Result<u64, StoreError> {
        let mut tx = self.retention_transaction().await?;
        let position = self.retention_positions.delivery();
        type Sample = (
            i64,
            i64,
            Option<String>,
            Option<uuid::Uuid>,
            Option<uuid::Uuid>,
            Option<uuid::Uuid>,
            Option<i64>,
            i64,
        );
        let sample: Sample = sqlx::query_as(include_str!("retention/updates.sql"))
            .bind(position.as_ref().map_or("-infinity", |p| p.stamp.as_str()))
            .bind(position.as_ref().map_or(uuid::Uuid::nil(), |p| p.universe))
            .bind(position.as_ref().map_or(uuid::Uuid::nil(), |p| p.epoch))
            .bind(position.as_ref().map_or(uuid::Uuid::nil(), |p| p.player))
            .bind(position.as_ref().map_or(0, |p| p.position))
            .bind(position.as_ref().map(|p| p.sweep_at))
            .fetch_one(&mut *tx)
            .await
            .map_err(db_error)?;
        let next = match (&sample.2, sample.3, sample.4, sample.5, sample.6) {
            (Some(stamp), Some(universe), Some(epoch), Some(player), Some(position)) => {
                Some(crate::retention::DeliveryPosition {
                    stamp: stamp.clone(),
                    universe,
                    epoch,
                    player,
                    position,
                    sweep_at: sample.7,
                })
            }
            (None, None, None, None, None) => None,
            _ => return Err(StoreError::CorruptData),
        };
        tx.commit().await.map_err(db_error)?;
        let limited = next.is_some();
        self.retention_positions.completed_delivery(next);
        self.observer
            .retention(None, "delivery", (sample.0, sample.1), limited);
        Ok(sample.0 as u64)
    }
}
