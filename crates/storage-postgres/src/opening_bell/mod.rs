//! Saturday's repeatable, epoch-bound operator and worker entry points.
use crate::{PgStore, ordering::Tx};
use orbit_application::*;
use orbit_engine::*;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
mod orders;
mod provision;
mod returns;
mod scene;
pub use orders::BellOrder;
type Result<T> = std::result::Result<T, WorldEditError>;

async fn enabled(tx: &mut Tx<'_>, u: UniverseId, e: Epoch) -> Result<bool> {
    Ok(
        sqlx::query_scalar(
            "SELECT coalesce(s001_opening_beat($1,$2) IN ('vigil','salvage'),false)",
        )
        .bind(u.0)
        .bind(e.0)
        .fetch_one(&mut **tx)
        .await?,
    )
}
pub(crate) async fn actor(tx: &mut Tx<'_>, u: UniverseId, e: Epoch, role: &str) -> Result<Binding> {
    let (player,account):(Uuid,Uuid)=sqlx::query_as("SELECT a.player,m.account FROM s001_opening_actors a JOIN universe_memberships m USING(universe,player)
        WHERE (a.universe,a.epoch,a.role)=($1,$2,$3) AND NOT EXISTS(SELECT FROM bot_participation bp WHERE bp.universe=a.universe AND bp.player=a.player)")
        .bind(u.0).bind(e.0).bind(role).fetch_one(&mut **tx).await?;
    Ok(Binding {
        universe: u,
        epoch: e,
        player: PlayerId(player),
        account: AccountId(account),
    })
}
pub(crate) async fn authorize_order(
    tx: &mut Tx<'_>,
    b: Binding,
    role: &str,
) -> std::result::Result<(), StoreError> {
    let ok:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM s001_opening_actors a JOIN universe_memberships m USING(universe,player)
        WHERE (a.universe,a.epoch,a.role,a.player,m.account)=($1,$2,$3,$4,$5)
        AND s001_opening_beat($1,$2) IN ('vigil','salvage')
        AND NOT EXISTS(SELECT FROM bot_participation bp WHERE bp.universe=a.universe AND bp.player=a.player))")
        .bind(b.universe.0).bind(b.epoch.0).bind(role).bind(b.player.0).bind(b.account.0).fetch_one(&mut **tx).await.map_err(crate::db_error)?;
    ok.then_some(()).ok_or(StoreError::Conflict)
}
/// Recheck a timed ambush in the admission transaction, including after a crash
/// between durable quote preparation and submission. Already admitted fleets settle normally.
pub(crate) async fn check_intercept(
    tx: &mut Tx<'_>,
    b: Binding,
    source: Uuid,
) -> std::result::Result<(), StoreError> {
    let row:Option<(Option<i64>,bool)>=sqlx::query_as("SELECT r.launch_at, r.state IN ('observed','waiting') AND NOT EXISTS(SELECT FROM s001_lighthouse_attempts a WHERE (a.universe,a.epoch,a.planet)=(r.universe,r.epoch,r.planet) AND a.ended_at IS NULL AND s001_lighthouse_active(a.universe,a.epoch)) AND EXISTS(SELECT FROM bodies moon WHERE moon.id=v.bell AND moon.universe=r.universe)
        FROM s001_bell_returns r JOIN s001_opening_bell v USING(universe,epoch) WHERE (r.universe,r.epoch,r.launch_source)=($1,$2,$3)")
        .bind(b.universe.0).bind(b.epoch.0).bind(source).fetch_optional(&mut **tx).await.map_err(crate::db_error)?;
    if let Some((scheduled, live)) = row {
        let at = crate::ordering::now(tx).await?;
        if !live || !scheduled.is_some_and(|t| (t..=t + 3000).contains(&at)) {
            return Err(StoreError::GameRejected(GameError::QuoteChanged));
        }
    }
    Ok(())
}
fn context(b: Binding) -> QueryContext {
    QueryContext {
        binding: b,
        request_id: Uuid::new_v4(),
    }
}
fn principal(b: Binding) -> Principal {
    Principal {
        universe: b.universe,
        player: b.player,
        account: b.account,
    }
}

impl PgStore {
    /// Worker-only deployments have no HTTP read or admission pools. Execute
    /// this controller's ordinary queries and commands on its existing worker budget.
    pub fn opening_controller(&self) -> std::result::Result<Self, StoreError> {
        let worker = self.worker_pool()?.clone();
        let mut scoped = self.clone();
        scoped.workloads.reads = Some(worker.clone());
        scoped.workloads.admission = Some(worker);
        Ok(scoped)
    }
    /// One indexed schedule read while the feature is off. Running scenes,
    /// purchased scans and timed intercepts share the worker's tick.
    pub async fn run_bell_work(&self) -> Result<bool> {
        let jobs=sqlx::query("WITH active AS MATERIALIZED (
                SELECT universe,epoch FROM s001_opening WHERE vigil_ms IS NOT NULL
                AND s001_opening_beat(universe,epoch) IN ('vigil','salvage')
            )
            SELECT a.universe,a.epoch,NULL::uuid AS source,NULL::uuid AS planet
            FROM active a JOIN universes u ON u.id=a.universe
            LEFT JOIN s001_opening_bell b ON (a.universe,a.epoch)=(b.universe,b.epoch)
            WHERE coalesce(b.stage,'new') NOT IN ('complete','silent')
               OR (u.global_chat_enabled AND (NOT b.signal_sent OR (b.stage='complete' AND b.taunt_sent AND NOT b.docking_sent)))
            UNION ALL SELECT a.universe,a.epoch,w.source,w.planet FROM active a
                JOIN s001_bell_watches w USING(universe,epoch) WHERE NOT w.done
            UNION ALL SELECT a.universe,a.epoch,r.launch_source,NULL FROM active a
                JOIN s001_bell_returns r USING(universe,epoch) WHERE r.state IN ('waiting','observed')")
            .fetch_all(self.worker_pool()?).await?;
        if let Err(err) = Box::pin(self.lighthouse_due()).await {
            orbit_application::orbit_log!(WARN,event="lighthouse_step_failed",error=%err)
        }
        let active = self.warfare_due().await? || !jobs.is_empty();
        for job in jobs {
            let u = UniverseId(job.try_get("universe")?);
            let e = Epoch(job.try_get("epoch")?);
            let source: Option<Uuid> = job.try_get("source")?;
            let planet: Option<Uuid> = job.try_get("planet")?;
            let outcome = match (source, planet) {
                (None, _) => self.advance_opening_bell(u, e).await,
                (Some(source), Some(planet)) => self
                    .opening_scan_returns(u, e, BodyId(planet), source)
                    .await
                    .map(|_| ()),
                (Some(source), None) => self.advance_bell_return(source).await,
            };
            if let Err(err) = outcome {
                orbit_application::orbit_log!(WARN,event="opening_bell_step_failed",universe=%u,epoch=%e,error=%err);
            }
        }
        Ok(active)
    }
    pub async fn opening_bell_status(&self, u: UniverseId, e: Epoch) -> Result<Value> {
        let row=sqlx::query("SELECT s001_opening_beat(u.id,u.epoch) AS beat,to_jsonb(b) AS installation,
            (SELECT level FROM building_levels WHERE body=b.bell AND building='SensorPhalanx') AS phalanx,
            (SELECT (amounts->>'deuterium')::bigint FROM bodies WHERE id=b.bell) AS fuel,
            (SELECT parent FROM moon_genesis WHERE id=b.bell) AS parent
            FROM universes u LEFT JOIN s001_opening_bell b ON (b.universe,b.epoch)=(u.id,u.epoch)
            WHERE (u.id,u.epoch)=($1,$2)").bind(u.0).bind(e.0).fetch_one(&self.pool).await?;
        Ok(
            json!({"beat":row.try_get::<Option<String>,_>("beat")?, "installation":row.try_get::<Option<Value>,_>("installation")?,
            "phalanx":row.try_get::<Option<i64>,_>("phalanx")?,"fuel_micro":row.try_get::<Option<i64>,_>("fuel")?,
            "moon_parent":row.try_get::<Option<Uuid>,_>("parent")?}),
        )
    }
}
