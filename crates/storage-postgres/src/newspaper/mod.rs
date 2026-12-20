use crate::{
    PgStore, db_error,
    ordering::{Tx, now},
};
use orbit_application::*;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

mod authors;
mod correspondence;
pub(crate) use correspondence::contact_tool;
mod desk;
mod feedback;
pub(crate) use desk::mutate as press_desk_mutate;
mod player;
mod publication;
pub(crate) use publication::{check_article, prepare_print_article, print_edition};
mod reads;
mod sections;
pub(crate) use reads::{mark_notice_read, press_unread, social_press_page};

fn decode<T: DeserializeOwned>(v: Value) -> Result<T, StoreError> {
    serde_json::from_value(v).map_err(|_| StoreError::CorruptData)
}
fn encode(v: impl Serialize) -> Result<Value, StoreError> {
    serde_json::to_value(v).map_err(|_| StoreError::CorruptData)
}
async fn scope(tx: &mut Tx<'_>, u: UniverseId, e: Epoch) -> Result<(), StoreError> {
    let actual: Uuid = sqlx::query_scalar("SELECT epoch FROM universes WHERE id=$1 FOR SHARE")
        .bind(u.0)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::NotFound)?;
    if actual != e.0 {
        return Err(StoreError::EpochChanged);
    }
    // Order player submissions, editorial mutations, publication and retry receipts at this desk.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 63))")
        .bind(format!("press:{u}:{e}"))
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(())
}
async fn record(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    k: DeskKind,
    id: Uuid,
) -> Result<DeskRecord, StoreError> {
    let row=sqlx::query("SELECT at_ms,revision,data FROM press_records WHERE universe=$1 AND epoch=$2 AND kind=$3 AND id=$4")
        .bind(u.0).bind(e.0).bind(k.as_str()).bind(id).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
    Ok(DeskRecord {
        id,
        kind: k,
        at: row.get("at_ms"),
        revision: row.get("revision"),
        data: row.get("data"),
    })
}
async fn insert(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    kind: DeskKind,
    at: i64,
    data: Value,
) -> Result<Uuid, StoreError> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES($1,$2,$3,$4,$5,$6)",
    )
    .bind(id)
    .bind(u.0)
    .bind(e.0)
    .bind(kind.as_str())
    .bind(at)
    .bind(data)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(id)
}
async fn revise(
    tx: &mut Tx<'_>,
    r: &DeskRecord,
    revision: i64,
    at: i64,
    data: Value,
    diagnose: &impl Fn(StoreError, &str) -> StoreError,
) -> Result<(), StoreError> {
    if r.revision != revision {
        return Err(diagnose(
            StoreError::Conflict,
            &format!(
                "{} {} revision {revision} is stale; current revision is {}.",
                r.kind.as_str(),
                r.id,
                r.revision
            ),
        ));
    }
    sqlx::query("UPDATE press_records SET revision=revision+1,data=$2,at_ms=$3 WHERE id=$1")
        .bind(r.id)
        .bind(data)
        .bind(at)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(())
}
struct Operation {
    u: UniverseId,
    e: Epoch,
    actor: Uuid,
    staff: bool,
    id: Uuid,
    hash: String,
}
impl Operation {
    fn new(
        u: UniverseId,
        e: Epoch,
        actor: Uuid,
        staff: bool,
        id: Uuid,
        action: &impl Serialize,
    ) -> Result<Self, StoreError> {
        Ok(Self {
            u,
            e,
            actor,
            staff,
            id,
            hash: orbit_engine::hash(&encode(action)?).0,
        })
    }
    async fn replay(&self, tx: &mut Tx<'_>) -> Result<Option<Uuid>, StoreError> {
        let row:Option<(String,Uuid)>=sqlx::query_as("SELECT intent_hash,result_id FROM press_command_receipts WHERE universe=$1 AND epoch=$2 AND actor=$3 AND staff=$4 AND command_id=$5")
        .bind(self.u.0).bind(self.e.0).bind(self.actor).bind(self.staff).bind(self.id).fetch_optional(&mut **tx).await.map_err(db_error)?;
        match row {
            Some((hash, id)) if hash == self.hash => Ok(Some(id)),
            Some(_) => Err(StoreError::Conflict),
            None => Ok(None),
        }
    }
    async fn remember(&self, tx: &mut Tx<'_>, id: Uuid) -> Result<(), StoreError> {
        sqlx::query("INSERT INTO press_command_receipts(universe,epoch,actor,staff,command_id,intent_hash,result_id) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(self.u.0).bind(self.e.0).bind(self.actor).bind(self.staff).bind(self.id).bind(&self.hash).bind(id).execute(&mut **tx).await.map_err(db_error)?;
        Ok(())
    }
}
async fn notice(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    p: PlayerId,
    subject: Uuid,
    kind: &str,
    at: i64,
) -> Result<(), StoreError> {
    let added=sqlx::query("INSERT INTO press_notices(universe,epoch,player,subject,kind,at_ms) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT (universe,epoch,player,kind,subject) DO NOTHING")
        .bind(u.0).bind(e.0).bind(p.0).bind(subject).bind(kind).bind(at).execute(&mut **tx).await.map_err(db_error)?;
    if added.rows_affected() > 0 && !crate::updates::invalidate_existing_viewer(tx, u, e, p).await?
    {
        tracing::warn!(event="press_notice_viewer_missing",universe=%u,subject=%subject,notice_kind=kind);
    }
    Ok(())
}
fn text(value: &str, max: usize) -> Result<(), StoreError> {
    if !valid_social_body(value) || value.chars().count() > max {
        Err(StoreError::Conflict)
    } else {
        Ok(())
    }
}
async fn check_artwork(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    path: &str,
) -> Result<(), StoreError> {
    if !newspaper_art_path(path) {
        return Err(StoreError::Conflict);
    }
    if let Some((scope, media)) = newspaper_alliance_media(path) {
        if scope != u.0 {
            return Err(StoreError::NotFound);
        }
        let alliance:Uuid=sqlx::query_scalar("SELECT alliance FROM alliance_media WHERE universe=$1 AND epoch=$2 AND id=$3 AND state='ready'").bind(u.0).bind(e.0).bind(media).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
        let presentation = crate::alliance_presentation::load(tx, alliance).await?;
        if !presentation.public_media_ids().contains(&media) {
            return Err(StoreError::NotFound);
        }
    }
    Ok(())
}
pub(crate) async fn player_illustration(
    tx: &mut Tx<'_>,
    u: UniverseId,
    p: PlayerId,
) -> Result<Option<String>, StoreError> {
    let symbol:Option<String>=sqlx::query_scalar("SELECT ei.recipe->>'symbol' FROM empire_insignias ei JOIN universe_memberships m ON m.universe=ei.universe AND m.account=ei.account WHERE m.universe=$1 AND m.player=$2 AND ei.recipe->>'symbol' IS NOT NULL").bind(u.0).bind(p.0).fetch_optional(&mut **tx).await.map_err(db_error)?;
    Ok(symbol.as_deref().and_then(newspaper_symbol_art))
}
/// Only published identity artwork is eligible: the active public crest/banner
/// or a symbol available to signed-out readers in the bundled catalog.
pub(crate) async fn alliance_illustration(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    id: Uuid,
) -> Result<Option<String>, StoreError> {
    let current: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM alliances WHERE universe=$1 AND epoch=$2 AND id=$3)",
    )
    .bind(u.0)
    .bind(e.0)
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    if !current {
        return Ok(None);
    }
    let public = crate::alliance_presentation::public(tx, id).await?;
    let media = public.identity.banner.map(|b| b.media_id);
    let media = match (media, public.identity.crest) {
        (Some(id), _) | (None, AllianceCrest::Upload { media_id: id }) => id,
        (None, AllianceCrest::Composition { recipe }) => {
            return Ok(newspaper_symbol_art(&recipe.symbol));
        }
    };
    let path = format!("/v1/universes/{u}/alliance-media/{media}");
    match check_artwork(tx, u, e, &path).await {
        Ok(()) => Ok(Some(path)),
        Err(StoreError::NotFound) => Ok(None),
        Err(e) => Err(e),
    }
}
async fn signed_source(tx: &mut Tx<'_>, b: Binding) -> Result<Value, StoreError> {
    let name = player_name(tx, b.universe, b.player).await?;
    let symbol = player_illustration(tx, b.universe, b.player).await?;
    let alliance: Option<Uuid> = sqlx::query_scalar(
        "SELECT alliance FROM alliance_memberships WHERE universe=$1 AND epoch=$2 AND player=$3",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(b.player.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?;
    let art = match alliance {
        Some(id) => alliance_illustration(tx, b.universe, b.epoch, id).await?,
        None => None,
    };
    Ok(
        json!({"player":b.player,"name":name,"symbol_art":symbol,"alliance":alliance,"alliance_art":art}),
    )
}
async fn player_name(tx: &mut Tx<'_>, u: UniverseId, p: PlayerId) -> Result<String, StoreError> {
    sqlx::query_scalar("SELECT a.name FROM accounts a JOIN universe_memberships m ON m.account=a.id WHERE m.universe=$1 AND m.player=$2")
        .bind(u.0).bind(p.0).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)
}

async fn next_closes_at(tx: &mut Tx<'_>, b: Binding, now: i64) -> Result<i64, StoreError> {
    // An operator can advance press time in a development universe. Once a run
    // prints a future edition, the player desk must offer the next unprinted slot.
    let last: Option<i64> = sqlx::query_scalar(
        "SELECT max(closes_at) FROM press_editions WHERE universe=$1 AND epoch=$2",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    let first: Option<i64> = sqlx::query_scalar(
        "SELECT first_deadline FROM press_activation WHERE universe=$1 AND epoch=$2",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(next_press_time(last.unwrap_or(now).max(now)).max(first.unwrap_or_default()))
}
