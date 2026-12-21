//! The yard grant and both supply waves use the same ordered inventory path.
use crate::{PgStore, binding, ordering::Tx};
use orbit_application::{Binding, StoreError, WorldEditError};
use orbit_engine::*;
use serde_json::{Value, json};
use uuid::Uuid;
mod control;
mod supply;
mod yard;
type Result<T> = std::result::Result<T, WorldEditError>;
const END: i64 = 1_799_006_400_000;

fn payload() -> Input {
    Input::Command(Command::RecallFleet {
        fleet: FleetId::default(),
    })
}

async fn state(tx: &mut Tx<'_>, b: Binding, r: &Ruleset) -> Result<GameState> {
    Ok(Box::pin(crate::progression_state::load(
        tx,
        b.universe,
        b.epoch,
        r,
        Actor::Player(b.player),
        &payload(),
        None,
    ))
    .await?)
}

struct Crew {
    at: i64,
    stopped: bool,
    sons: bool,
    restricted: bool,
    kits: i64,
}
async fn crew(tx: &mut Tx<'_>, b: Binding) -> Result<Option<Crew>> {
    let row = sqlx::query_as::<_, (i64, bool, bool, Value, i64)>(
        "SELECT s001_opening_now(o.rehearsal_ms),m.stopped,c.sons,p.data,m.kits
        FROM s001_mobilization m JOIN s001_opening o USING(universe,epoch)
        JOIN s001_industrial_crews c USING(universe,epoch)
        JOIN player_policies p ON (p.universe,p.id)=(c.universe,c.player)
        WHERE (c.universe,c.epoch,c.player,c.account)=($1,$2,$3,$4)
        AND NOT m.withheld AND s001_opening_now(o.rehearsal_ms)>=m.start_ms
        AND s001_opening_beat($1,$2)='salvage'",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(b.player.0)
    .bind(b.account.0)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((at, stopped, sons, data, kits)) = row else {
        return Ok(None);
    };
    let p: PlayerPolicy = crate::ordering::decode_supported(data)?;
    let restricted = p.vacation.is_active()
        || p.lifecycle != PlayerLifecycle::Active
        || p.require_gameplay(crate::ordering::now(tx).await?).is_err();
    Ok(Some(Crew {
        at,
        stopped,
        sons,
        restricted,
        kits,
    }))
}

pub(crate) async fn briefing(tx: &mut Tx<'_>, b: Binding, data: &mut Value) -> Result<()> {
    let Some(c) = crew(tx, b).await? else {
        return Ok(());
    };
    let receipt: Option<Value> = sqlx::query_scalar(
        "SELECT receipt FROM s001_nanites WHERE (universe,epoch,account)=($1,$2,$3)",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(b.account.0)
    .fetch_optional(&mut **tx)
    .await?;
    let supplies:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('planet',planet,'due',due_at,'at',delivered_at,'cargo',cargo,'kits',least(missing_satellites,$5)) FROM s001_supply
        WHERE (universe,epoch,account,player)=($1,$2,$3,$4) ORDER BY ordered_at")
        .bind(b.universe.0).bind(b.epoch.0).bind(b.account.0).bind(b.player.0).bind(c.kits).fetch_all(&mut **tx).await?;
    let r = crate::facts::rules(tx, b.universe).await?;
    let s = state(tx, b, &r).await?;
    let yards = yard::compare(&s, &r, crate::ordering::now(tx).await?)?;
    data["mobilization"] = json!({"stopped":c.stopped,"restricted":c.restricted,"closed":c.at>=END,"end":END,"yards":yards,"receipt":receipt,"supplies":supplies});
    Ok(())
}

async fn ordered_time(tx: &mut Tx<'_>, u: UniverseId) -> Result<i64> {
    let at = crate::ordering::now(tx).await?;
    if sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT FROM pending_inputs WHERE universe=$1 AND at_ms<=$2)",
    )
    .bind(u.0)
    .bind(at)
    .fetch_one(&mut **tx)
    .await?
    {
        return Err("ordered work pending".into());
    }
    Ok(at)
}

async fn deliver(
    tx: &mut Tx<'_>,
    b: Binding,
    r: &Ruleset,
    at: i64,
    source: Uuid,
    edit: Value,
) -> Result<()> {
    crate::world_edit::fence_world_edits(tx, b.universe, at).await?;
    let step = OrderedInput {
        schema_version: 4,
        protocol: 4,
        id: InputId(source),
        universe: b.universe,
        epoch: b.epoch,
        actor: Actor::Scheduler,
        at,
        phase: 1,
        sequence: crate::ordering::next_sequence(tx, b.universe).await?,
        profile_hash: r.hash.clone(),
        payload: payload(),
    };
    Box::pin(crate::salvage::seed::apply_edit(
        tx,
        r,
        &step,
        b.player.0,
        serde_json::from_value(edit)?,
    ))
    .await?;
    Ok(())
}

pub(crate) async fn install(tx: &mut Tx<'_>, b: Binding, planet: Uuid, quote: Uuid) -> Result<()> {
    binding::require_gameplay(tx, b.universe, b.player).await?;
    let c = crew(tx, b)
        .await?
        .filter(|c| !c.stopped && !c.restricted && c.at < END)
        .ok_or(StoreError::Conflict)?;
    let at = ordered_time(tx, b.universe).await?;
    let r = crate::facts::rules(tx, b.universe).await?;
    let s = state(tx, b, &r).await?;
    let y = yard::compare(&s, &r, at)?
        .into_iter()
        .find(|y| y.planet == planet && y.quote == quote && y.ready)
        .ok_or(StoreError::Conflict)?;
    let source = Uuid::new_v4();
    let receipt = json!({"at":c.at,"yard":y});
    let changed = sqlx::query(
        "INSERT INTO s001_nanites(universe,epoch,account,player,planet,source,sons,at_ms,receipt)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT DO NOTHING",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(b.account.0)
    .bind(b.player.0)
    .bind(planet)
    .bind(source)
    .bind(c.sons)
    .bind(c.at)
    .bind(&receipt)
    .execute(&mut **tx)
    .await?;
    if changed.rows_affected() != 1 {
        return Err(StoreError::Conflict.into());
    }
    deliver(tx,b,&r,at,source,json!({"op":"give","planet":receipt["yard"]["coordinates"],"buildings":{"NaniteFactory":1},"resources":y.aid})).await
}
