use super::rooms::{Room, resolve};
use super::*;
use crate::ordering::now;

async fn recipients(tx: &mut Tx<'_>, b: Binding, room: &ChatRoom) -> Result<Vec<Uuid>, StoreError> {
    let alliance = match room {
        ChatRoom::Alliance { alliance } => Some(*alliance),
        _ => None,
    };
    let peer = match room {
        ChatRoom::Direct { player } => Some(player.0),
        _ => None,
    };
    sqlx::query_scalar(
        "SELECT m.player FROM universe_memberships m
         WHERE m.universe=$1
           AND ($4::uuid IS NULL OR EXISTS(SELECT 1 FROM alliance_memberships am WHERE am.universe=$1 AND am.epoch=$2 AND am.player=m.player AND am.alliance=$4))
           AND ($5::uuid IS NULL OR m.player=$3 OR m.player=$5)
           AND NOT EXISTS (SELECT 1 FROM player_blocks x WHERE x.universe=$1 AND x.epoch=$2
             AND ((x.blocker=m.player AND x.blocked=$3) OR (x.blocker=$3 AND x.blocked=m.player)))
         ORDER BY m.player"
    )
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.player.0)
        .bind(alliance)
        .bind(peer)
     .fetch_all(&mut **tx)
        .await.map_err(db_error)
}
async fn send(tx: &mut Tx<'_>, b: Binding, room: Room, body: &str) -> Result<(), StoreError> {
    if let ChatRoom::Direct { player } = room.room {
        let (low, high) = social::pair(b, player)?;
        sqlx::query("INSERT INTO chat_direct_rooms(universe,epoch,player_low,player_high) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING")
            .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(low)
        .bind(high)
        .execute(&mut **tx)
        .await.map_err(db_error)?;
    }
    let sender_name = social::known_player(tx, b, b.player).await?;
    let at = now(tx).await?;
    sqlx::query("INSERT INTO chat_messages(id,universe,epoch,room,sender,sender_name,body,sent_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(Uuid::new_v4())
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(&room.key)
        .bind(b.player.0)
        .bind(sender_name)
        .bind(body)
        .bind(at)
        .execute(&mut **tx)
        .await.map_err(db_error)?;
    let viewers = recipients(tx, b, &room.room).await?;
    notify(tx, b.universe, b.epoch, &viewers).await
}
async fn read(tx: &mut Tx<'_>, b: Binding, room: Room, through: &str) -> Result<(), StoreError> {
    let through = through
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0 && n.to_string() == through)
        .ok_or(StoreError::Conflict)?;
    // Acknowledge the exact message the reader reached. An out-of-order ack
    // cannot clear newer arrivals. Check the source row by primary key even if
    // a burst pushed the already-delivered message out of the visible window.
    let visible: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM chat_messages m
         WHERE m.sequence=$4 AND m.universe=$1 AND m.epoch=$2 AND m.room=$5 AND m.sent_at>=$6
           AND m.sequence>COALESCE((SELECT p.history_after FROM chat_read_positions p
             WHERE p.universe=$1 AND p.epoch=$2 AND p.player=$3 AND p.room=$5),0)
           AND NOT EXISTS(SELECT 1 FROM player_blocks x WHERE x.universe=$1 AND x.epoch=$2
             AND ((x.blocker=$3 AND x.blocked=m.sender) OR (x.blocker=m.sender AND x.blocked=$3))))"
    )
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.player.0)
        .bind(through)
        .bind(&room.key)
        .bind(room.joined_at)
     .fetch_one(&mut **tx)
        .await.map_err(db_error)?;
    if !visible {
        return Err(StoreError::NotFound);
    }
    let advanced = sqlx::query(
        "INSERT INTO chat_read_positions(universe,epoch,player,room,read_through) VALUES($1,$2,$3,$4,$5)
         ON CONFLICT(universe,epoch,player,room) DO UPDATE SET read_through=EXCLUDED.read_through
         WHERE chat_read_positions.read_through<EXCLUDED.read_through"
    )
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.player.0)
        .bind(room.key)
        .bind(through)
     .execute(&mut **tx)
        .await.map_err(db_error)?
        .rows_affected();
    if advanced > 0 {
        notify(tx, b.universe, b.epoch, &[b.player.0]).await?;
    }
    Ok(())
}
impl PgStore {
    pub(crate) async fn commit_chat(
        &self,
        q: ChatCommandRequest,
    ) -> Result<ChatCommandResult, StoreError> {
        let mut tx = self.begin_tx(self.admission_pool()?).await?;
        let result = self.commit_chat_in(&mut tx, q).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(result)
    }

    pub(crate) async fn commit_chat_in(
        &self,
        tx: &mut Tx<'_>,
        q: ChatCommandRequest,
    ) -> Result<ChatCommandResult, StoreError> {
        if let ChatAction::Send { body, .. } = &q.action
            && !valid_chat_body(body)
        {
            return Err(StoreError::Conflict);
        }
        let b = q.context.binding;
        social::lock(tx, b).await?;
        let hash = orbit_engine::hash(&serde_json::json!({"binding":b,"chat":q.action})).0;
        crate::command_window::check(tx, q.command_id).await?;
        // Share the existing social idempotency scope and retention policy.
        let existing: Option<String> = sqlx::query_scalar(
            "SELECT intent_hash FROM social_command_receipts WHERE universe=$1 AND epoch=$2 AND account=$3 AND player=$4 AND command_id=$5"
        )
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.account.0)
        .bind(b.player.0)
        .bind(q.command_id)
         .fetch_optional(&mut **tx)
        .await.map_err(db_error)?;
        let result = ChatCommandResult {
            command_id: q.command_id,
        };
        if let Some(previous) = existing {
            if previous != hash {
                return Err(StoreError::Conflict);
            }
            return Ok(result);
        }
        if !matches!(q.action, ChatAction::Read { .. }) {
            crate::binding::require_gameplay(tx, b.universe, b.player).await?;
        }
        crate::bots::charge(tx, b, "social", q.command_id, true).await?;
        match q.action {
            ChatAction::Send { room, body } => {
                let room = resolve(tx, b, &room).await?;
                send(tx, b, room, &body).await?;
            }
            ChatAction::Read { room, through } => {
                let room = resolve(tx, b, &room).await?;
                read(tx, b, room, &through).await?;
            }
        }
        sqlx::query("INSERT INTO social_command_receipts(universe,epoch,account,player,command_id,intent_hash,result) VALUES($1,$2,$3,$4,$5,$6,$7)")
            .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.account.0)
        .bind(b.player.0)
        .bind(q.command_id)
        .bind(hash)
            .bind(sqlx::types::Json(&result))
        .execute(&mut **tx)
        .await.map_err(db_error)?;
        crate::command_window::check(tx, q.command_id).await?;
        Ok(result)
    }
}
