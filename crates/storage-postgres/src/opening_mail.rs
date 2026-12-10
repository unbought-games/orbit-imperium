use crate::{PgStore, db_error, opening_worker::command_id, ordering::Tx, social};
use orbit_application::*;
use serde_json::{Value, json};
use uuid::Uuid;

// No caller-supplied player, account, room, recipient or epoch. The key binds all
// of these to the live character and the original addressed message.
async fn actor(tx: &mut Tx<'_>, u: Uuid, digest: &str) -> Result<(Binding, String), StoreError> {
    let (e, account, player, role): (Uuid, Uuid, Uuid, String) = sqlx::query_as(
        "SELECT a.epoch,m.account,a.player,a.role
        FROM s001_opening_actors a JOIN universes w ON (w.id,w.epoch)=(a.universe,a.epoch)
        JOIN universe_memberships m ON (m.universe,m.player)=(a.universe,a.player)
        WHERE a.universe=$1 AND a.inbox_key_digest=$2 AND CASE a.role WHEN 'tern' THEN s001_opening_beat($1,a.epoch) IS NOT NULL
          ELSE s001_opening_beat($1,a.epoch) IN ('vigil','salvage') END FOR SHARE OF a,w",
    )
    .bind(u)
    .bind(digest)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?.ok_or(StoreError::NotFound)?;
    Ok((
        Binding {
            universe: UniverseId(u),
            epoch: Epoch(e),
            player: PlayerId(player),
            account: AccountId(account),
        },
        role,
    ))
}

impl PgStore {
    pub(crate) async fn character_mail(
        &self,
        u: Uuid,
        digest: &str,
        op: OpeningMail,
    ) -> Result<Value, StoreError> {
        let mut tx = self.begin_tx(self.admission_pool()?).await?;
        let (b, role) = actor(&mut tx, u, digest).await?;
        social::lock(&mut tx, b).await?;
        let result = match op {
            OpeningMail::Inbox => {
                let messages: Vec<Value> = sqlx::query_scalar(
                    "SELECT to_jsonb(m)-'addressed' FROM s001_correspondence($1,$2,$3,$4) m
                    WHERE addressed AND NOT EXISTS (SELECT FROM s001_opening_replies r WHERE (r.universe,r.epoch,r.role,r.channel,r.inbound)=($1,$2,$4,m.channel,m.id))
                    ORDER BY at_ms,id LIMIT 50",
                )
                .bind(u)
                .bind(b.epoch.0)
                .bind(b.player.0)
                .bind(&role)
                .fetch_all(&mut *tx)
                .await
                .map_err(db_error)?;
                json!({"role":role,"player":b.player,"messages":messages})
            }
            OpeningMail::Read { channel, inbound } => {
                let source = source(&mut tx, b, &role, &channel, inbound).await?;
                let history: Vec<Value> = sqlx::query_scalar(
                    "SELECT to_jsonb(m)-'addressed' FROM s001_correspondence($1,$2,$3,$4) m
                    WHERE channel=$5 AND (channel='global' OR peer=$6) ORDER BY at_ms DESC,id DESC LIMIT 50",
                )
                .bind(u)
                .bind(b.epoch.0)
                .bind(b.player.0)
                .bind(&role)
                .bind(&channel)
                .bind(source.0)
                .fetch_all(&mut *tx)
                .await
                .map_err(db_error)?;
                let receipt = receipt(&mut tx, b, &role, &channel, inbound).await?;
                json!({"source":source.1,"recent_newest_first":history,"reply_command":receipt.map(|r|r.0)})
            }
            OpeningMail::Reply {
                channel,
                inbound,
                body,
            } => {
                let id = self
                    .reply_to_character_message(&mut tx, b, &role, &channel, inbound, body)
                    .await?;
                json!({"command_id":id})
            }
        };
        tx.commit().await.map_err(db_error)?;
        Ok(result)
    }

    async fn reply_to_character_message(
        &self,
        tx: &mut Tx<'_>,
        b: Binding,
        role: &str,
        channel: &str,
        inbound: Uuid,
        body: String,
    ) -> Result<Uuid, StoreError> {
        let digest = token_digest(&body);
        if let Some((id, existing)) = receipt(tx, b, role, channel, inbound).await? {
            return if existing == digest {
                Ok(id)
            } else {
                Err(StoreError::Conflict)
            };
        }
        let (peer, _) = source(tx, b, role, channel, inbound).await?;
        let id = command_id(tx).await?;
        let context = QueryContext {
            binding: b,
            request_id: id,
        };
        if channel == "mail" {
            self.commit_social_in(
                tx,
                SocialCommandRequest {
                    context,
                    command_id: id,
                    action: SocialAction::Send {
                        player: PlayerId(peer),
                        body,
                    },
                },
            )
            .await?;
        } else {
            let room = match channel {
                "global" => ChatRoom::Global,
                "direct" => ChatRoom::Direct {
                    player: PlayerId(peer),
                },
                _ => return Err(StoreError::NotFound),
            };
            self.commit_chat_in(
                tx,
                ChatCommandRequest {
                    context,
                    command_id: id,
                    action: ChatAction::Send { room, body },
                },
            )
            .await?;
        }
        sqlx::query(
            "INSERT INTO s001_opening_replies(universe,epoch,role,channel,inbound,peer,command_id,body_digest)
             VALUES($1,$2,$3,$4,$5,$6,$7,$8)"
        )
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(role)
        .bind(channel)
         .bind(inbound)
        .bind(peer)
        .bind(id)
        .bind(digest)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
        Ok(id)
    }
}

async fn source(
    tx: &mut Tx<'_>,
    b: Binding,
    role: &str,
    channel: &str,
    inbound: Uuid,
) -> Result<(Uuid, Value), StoreError> {
    sqlx::query_as(
        "SELECT peer,to_jsonb(m)-'addressed' FROM s001_correspondence($1,$2,$3,$4) m WHERE channel=$5 AND id=$6 AND addressed",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(b.player.0)
    .bind(role)
    .bind(channel)
    .bind(inbound)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?.ok_or(StoreError::NotFound)
}

async fn receipt(
    tx: &mut Tx<'_>,
    b: Binding,
    role: &str,
    channel: &str,
    inbound: Uuid,
) -> Result<Option<(Uuid, String)>, StoreError> {
    sqlx::query_as(
        "SELECT command_id,body_digest FROM s001_opening_replies WHERE (universe,epoch,role,channel,inbound)=($1,$2,$3,$4,$5)",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(role)
    .bind(channel)
    .bind(inbound)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)
}
