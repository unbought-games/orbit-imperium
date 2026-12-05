use super::*;
use sqlx::postgres::PgRow;

pub(super) struct Room {
    pub room: ChatRoom,
    pub key: String,
    pub label: String,
    pub joined_at: i64,
}
impl Room {
    fn global() -> Self {
        Self {
            room: ChatRoom::Global,
            key: "global".into(),
            label: "Global".into(),
            joined_at: 0,
        }
    }
    fn direct(b: Binding, player: PlayerId, label: String) -> Self {
        Self {
            room: ChatRoom::Direct { player },
            key: direct_key(b.player.0, player.0),
            label,
            joined_at: 0,
        }
    }
    pub fn limit(&self) -> i32 {
        match self.room {
            ChatRoom::Global => 50,
            _ => 100,
        }
    }
}
async fn global_enabled(tx: &mut Tx<'_>, b: Binding) -> Result<bool, StoreError> {
    sqlx::query_scalar("SELECT global_chat_enabled FROM universes WHERE id=$1")
        .bind(b.universe.0)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)
}
async fn alliance_room(tx: &mut Tx<'_>, b: Binding) -> Result<Option<Room>, StoreError> {
    let row: Option<(Uuid, String, i64)> = sqlx::query_as(
        "SELECT m.alliance,a.name,m.joined_at FROM alliance_memberships m JOIN alliances a ON a.id=m.alliance
         WHERE m.universe=$1 AND m.epoch=$2 AND m.player=$3"
    )
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.player.0)
      .fetch_optional(&mut **tx)
        .await.map_err(db_error)?;
    Ok(row.map(|(alliance, label, joined_at)| Room {
        room: ChatRoom::Alliance { alliance },
        key: alliance_key(alliance),
        label,
        joined_at,
    }))
}
pub(super) async fn resolve(
    tx: &mut Tx<'_>,
    b: Binding,
    room: &ChatRoom,
) -> Result<Room, StoreError> {
    match room {
        ChatRoom::Global if global_enabled(tx, b).await? => Ok(Room::global()),
        ChatRoom::Alliance { alliance } => alliance_room(tx, b)
            .await?
            .filter(|r| matches!(r.room, ChatRoom::Alliance{alliance:id} if id==*alliance))
            .ok_or(StoreError::NotFound),
        ChatRoom::Direct { player }
            if *player != b.player && !social::blocked(tx, b, *player).await? =>
        {
            Ok(Room::direct(
                b,
                *player,
                social::known_player(tx, b, *player).await?,
            ))
        }
        _ => Err(StoreError::NotFound),
    }
}

async fn list(tx: &mut Tx<'_>, b: Binding) -> Result<Vec<Room>, StoreError> {
    let mut rooms = Vec::new();
    if global_enabled(tx, b).await? {
        rooms.push(Room::global());
    }
    rooms.extend(alliance_room(tx, b).await?);
    let direct: Vec<(Uuid, String)> = sqlx::query_as(
        "WITH peers AS (
            SELECT CASE WHEN player_low=$3 THEN player_high ELSE player_low END AS player
            FROM chat_direct_rooms
            WHERE universe=$1 AND epoch=$2 AND (player_low=$3 OR player_high=$3)
         )
         SELECT p.player,a.name FROM peers p
         JOIN universe_memberships m ON m.universe=$1 AND m.player=p.player
         JOIN accounts a ON a.id=m.account
         WHERE NOT EXISTS (SELECT 1 FROM player_blocks x WHERE x.universe=$1 AND x.epoch=$2
            AND ((x.blocker=$3 AND x.blocked=p.player) OR (x.blocker=p.player AND x.blocked=$3)))",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(b.player.0)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    rooms.extend(
        direct
            .into_iter()
            .map(|(p, label)| Room::direct(b, PlayerId(p), label)),
    );
    Ok(rooms)
}

fn message(row: &PgRow) -> Result<ChatMessage, StoreError> {
    Ok(ChatMessage {
        sequence: row
            .try_get::<i64, _>("sequence")
            .map_err(db_error)?
            .to_string(),
        id: row.try_get("id").map_err(db_error)?,
        sender: PlayerId(row.try_get("sender").map_err(db_error)?),
        sender_name: row.try_get("sender_name").map_err(db_error)?,
        body: row.try_get("body").map_err(db_error)?,
        sent_at: row.try_get("sent_at").map_err(db_error)?,
    })
}

async fn summaries(
    tx: &mut Tx<'_>,
    b: Binding,
    rooms: Vec<Room>,
) -> Result<Vec<ChatRoomSummary>, StoreError> {
    let keys: Vec<_> = rooms.iter().map(|r| r.key.as_str()).collect();
    let since: Vec<_> = rooms.iter().map(|r| r.joined_at).collect();
    let limits: Vec<_> = rooms.iter().map(Room::limit).collect();
    let rows = sqlx::query(
        "SELECT p.read_through,l.*,c.unread FROM unnest($4::text[], $5::bigint[], $6::integer[])
           WITH ORDINALITY AS r(key,since,lim,ordinal)
         LEFT JOIN chat_read_positions p ON p.universe=$1 AND p.epoch=$2 AND p.player=$3 AND p.room=r.key
         LEFT JOIN LATERAL (SELECT * FROM visible_chat_messages($1,$2,$3,r.key,r.since,1) ORDER BY sequence DESC LIMIT 1) l ON true
         CROSS JOIN LATERAL (
             SELECT count(*) AS unread FROM visible_chat_messages($1,$2,$3,r.key,r.since,r.lim)
             WHERE sender<>$3 AND sequence>COALESCE(p.read_through,0)
         ) c ORDER BY r.ordinal"
    )
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.player.0)
        .bind(keys)
        .bind(since)
        .bind(limits)
     .fetch_all(&mut **tx)
        .await.map_err(db_error)?;
    let mut summaries = rooms
        .into_iter()
        .zip(rows)
        .map(|(room, row)| {
            Ok(ChatRoomSummary {
                room: room.room,
                label: room.label,
                latest: row
                    .try_get::<Option<Uuid>, _>("id")
                    .map_err(db_error)?
                    .map(|_| message(&row))
                    .transpose()?,
                unread: row.try_get::<i64, _>("unread").map_err(db_error)? as u32,
                read_through: row
                    .try_get::<Option<i64>, _>("read_through")
                    .map_err(db_error)?
                    .unwrap_or_default()
                    .to_string(),
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    summaries.sort_by_key(|s| match s.room {
        ChatRoom::Global => (0, 0),
        ChatRoom::Alliance { .. } => (1, 0),
        ChatRoom::Direct { .. } => (2, -s.latest.as_ref().map_or(0, |m| m.sent_at)),
    });
    Ok(summaries)
}
impl PgStore {
    pub(crate) async fn read_chat(&self, q: ChatQueryRequest) -> Result<ChatView, StoreError> {
        let b = q.context.binding;
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        crate::binding::check_read(&mut tx, b).await?;
        crate::bots::observe(&mut tx, b).await?;
        let (rooms, messages) = match q.query {
            ChatQuery::Rooms => (list(&mut tx, b).await?, Vec::new()),
            ChatQuery::History { room } => {
                let room = resolve(&mut tx, b, &room).await?;
                let rows = sqlx::query(
                    "SELECT * FROM visible_chat_messages($1,$2,$3,$4,$5,$6) ORDER BY sequence",
                )
                .bind(b.universe.0)
                .bind(b.epoch.0)
                .bind(b.player.0)
                .bind(&room.key)
                .bind(room.joined_at)
                .bind(room.limit())
                .fetch_all(&mut *tx)
                .await
                .map_err(db_error)?;
                let messages = rows.iter().map(message).collect::<Result<Vec<_>, _>>()?;
                (vec![room], messages)
            }
        };
        let rooms = summaries(&mut tx, b, rooms).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(ChatView {
            binding: b,
            request_id: q.context.request_id,
            rooms,
            messages,
        })
    }
}
