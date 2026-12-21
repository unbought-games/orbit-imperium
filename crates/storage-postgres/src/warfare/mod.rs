//! The commander decides from owned stock, public addresses and paid reports.
//! Every flight still enters through the recruiter's ordinary admission path.
use crate::{
    PgStore, db_error,
    opening_bell::{self, BellOrder},
    ordering::Tx,
};
use orbit_application::*;
use orbit_engine::*;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
mod command;
mod deploy;
mod history;
mod observe;
pub(crate) use history::{annotate, briefing, capture};
type Result<T> = std::result::Result<T, WorldEditError>;
const HOUR: i64 = 3_600_000;

#[derive(Clone, Copy)]
struct Post {
    b: Binding,
    vigil: BodyId,
    bell: BodyId,
    now: i64,
    elapsed: i64,
}
impl Post {
    fn key(self, tag: &str) -> Uuid {
        derived_id(InputId(self.b.epoch.0), &format!("warfare:{tag}"))
    }
    async fn plan(self, tx: &mut Tx<'_>, order: Plan) -> Result<()> {
        let (target, player) = match &order.intent {
            BellOrder::Launch { intent } => match intent.destination {
                MissionDestination::Body {
                    id, expected_owner, ..
                } => (id, expected_owner),
                _ => return Err("expected a named destination".into()),
            },
            BellOrder::Scan { planet } => (*planet, order.scan_owner.ok_or("missing port owner")?),
        };
        // A reservation covers the quote/receipt gap. The rolling limit starts
        // at actual launch, and an entire return leg still ties up the squadron.
        if order.heavy {
            sqlx::query("SELECT 1 FROM s001_warfare WHERE (universe,epoch)=($1,$2) FOR UPDATE")
                .bind(self.b.universe.0)
                .bind(self.b.epoch.0)
                .fetch_one(&mut **tx)
                .await?;
            let busy: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT FROM s001_warfare_orders o
                LEFT JOIN mission_fleets f ON (o.universe,o.result)=(f.universe,f.id)
                WHERE (o.universe,o.epoch)=($1,$2) AND o.heavy AND NOT o.rejected
                AND (o.result IS NULL OR f.data->>'leg' IN ('Outbound','Returning','Holding')
                OR (o.player=$3 AND o.launched_at>$4)))",
            )
            .bind(self.b.universe.0)
            .bind(self.b.epoch.0)
            .bind(player.0)
            .bind(self.now - 24 * HOUR)
            .fetch_one(&mut **tx)
            .await?;
            if busy {
                return Ok(());
            }
        }
        sqlx::query("INSERT INTO s001_warfare_orders(universe,epoch,source,task,target,player,intent,due_at,expires,evidence,return_at,heavy)
          SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12 WHERE s001_warfare_active($1,$2) ON CONFLICT DO NOTHING")
          .bind(self.b.universe.0).bind(self.b.epoch.0).bind(order.source).bind(order.task).bind(target.0).bind(player.0)
          .bind(json!(order.intent)).bind(order.due).bind(order.expires).bind(order.evidence).bind(order.eta).bind(order.heavy).execute(&mut **tx).await?;
        Ok(())
    }
}
struct Plan {
    source: Uuid,
    task: &'static str,
    intent: BellOrder,
    due: i64,
    expires: i64,
    evidence: Option<Uuid>,
    eta: Option<i64>,
    scan_owner: Option<PlayerId>,
    heavy: bool,
}
impl Plan {
    fn new(source: Uuid, task: &'static str, intent: BellOrder, due: i64) -> Self {
        Self {
            source,
            task,
            intent,
            due,
            expires: due + 600_000,
            evidence: None,
            eta: None,
            scan_owner: None,
            heavy: false,
        }
    }
}
impl PgStore {
    pub async fn warfare_schedule(
        &self,
        u: UniverseId,
        e: Epoch,
        start: i64,
        end: i64,
    ) -> Result<()> {
        let n=sqlx::query("INSERT INTO s001_warfare(universe,epoch,start_ms,end_ms)
          SELECT $1,$2,$3,$4 FROM universes w JOIN s001_opening o ON (w.id,w.epoch)=(o.universe,o.epoch)
          JOIN s001_salvage s ON (s.universe,s.epoch)=(o.universe,o.epoch)
          WHERE (w.id,w.epoch)=($1,$2) AND o.salvage_ms<=$3
          ON CONFLICT(universe,epoch) DO UPDATE SET start_ms=EXCLUDED.start_ms
          WHERE (s001_warfare.start_ms,s001_warfare.end_ms)=($3,$4) AND NOT s001_warfare.stopped")
          .bind(u.0).bind(e.0).bind(start).bind(end).execute(&self.pool).await?.rows_affected();
        if n != 1 {
            return Err(
                "check epoch, installed salvage schedule and immutable warfare schedule".into(),
            );
        }
        Ok(())
    }
    pub async fn warfare_stop(&self, u: UniverseId, e: Epoch) -> Result<()> {
        sqlx::query("UPDATE s001_warfare SET stopped=true WHERE (universe,epoch)=($1,$2)")
            .bind(u.0)
            .bind(e.0)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    pub async fn warfare_status(&self, u: UniverseId, e: Epoch) -> Result<Value> {
        Ok(sqlx::query_scalar("SELECT jsonb_build_object('active',s001_warfare_active($1,$2),'schedule',to_jsonb(w),
          'depots',(SELECT jsonb_agg(jsonb_build_object('body',d.body,'name',b.name,'coordinates',jsonb_build_array(b.galaxy,b.system,b.position),'stock',b.amounts) ORDER BY b.name)
            FROM s001_warfare_depots d JOIN bodies b ON b.id=d.body WHERE (d.universe,d.epoch)=($1,$2)),
          'scans_left',(SELECT (b.amounts->>'deuterium')::bigint/$3 FROM s001_opening_bell v JOIN bodies b ON (b.id,b.owner)=(v.bell,v.recruiter) WHERE (v.universe,v.epoch)=($1,$2)),
          'orders',(SELECT jsonb_agg(jsonb_build_object('source',source,'task',task,'result',result,'rejected',rejected,'refusal',refusal,'due_at',due_at,'heavy',heavy,
             'launched_at',launched_at,'leg',f.data->>'leg','deadline',f.data->'due_at') ORDER BY due_at DESC)
             FROM s001_warfare_orders o LEFT JOIN mission_fleets f ON f.id=o.result WHERE (o.universe,o.epoch)=($1,$2)))
          FROM universes u LEFT JOIN s001_warfare w ON (w.universe,w.epoch)=(u.id,u.epoch) WHERE (u.id,u.epoch)=($1,$2)")
          .bind(u.0).bind(e.0).bind(PHALANX_COST_V1).fetch_one(&self.pool).await?)
    }
    pub(crate) async fn warfare_due(&self) -> Result<bool> {
        let jobs:Vec<(Uuid,Uuid)>=sqlx::query_as("SELECT universe,epoch FROM s001_warfare w WHERE s001_warfare_active(universe,epoch)
          OR EXISTS(SELECT FROM s001_warfare_orders o JOIN s001_bell_orders b USING(universe,epoch,source)
            WHERE (o.universe,o.epoch)=(w.universe,w.epoch) AND o.result IS NULL AND NOT o.rejected)")
          .fetch_all(&self.pool).await?;
        let mut urgent = false;
        for (u, e) in jobs {
            match Box::pin(self.advance_warfare(UniverseId(u), Epoch(e))).await {
                Ok(due) => urgent |= due,
                Err(err) => {
                    orbit_application::orbit_log!(WARN,event="warfare_step_failed",universe=%u,error=%err)
                }
            }
        }
        Ok(urgent)
    }
    pub async fn advance_warfare(&self, u: UniverseId, e: Epoch) -> Result<bool> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let now = crate::ordering::now(&mut tx).await?;
        let row:Option<(Uuid,Uuid,i64,bool,bool)>=sqlx::query_as("SELECT v.vigil,v.bell,s001_opening_now(o.rehearsal_ms)-w.start_ms,w.installed_at IS NOT NULL,w.vigil_at IS NOT NULL
          FROM s001_warfare w JOIN s001_opening o USING(universe,epoch) JOIN s001_opening_bell v USING(universe,epoch)
          WHERE (w.universe,w.epoch)=($1,$2) AND s001_warfare_active($1,$2)")
          .bind(u.0).bind(e.0).fetch_optional(&mut *tx).await?;
        if row.is_none() && !sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT FROM s001_warfare_orders o JOIN s001_bell_orders b USING(universe,epoch,source) WHERE (universe,epoch)=($1,$2) AND result IS NULL AND NOT rejected)")
            .bind(u.0).bind(e.0).fetch_one(&mut *tx).await? {return Ok(false)}
        let b = opening_bell::actor(&mut tx, u, e, "recruiter").await?;
        tx.commit().await?;
        if let Some((vigil, bell, elapsed, installed, ready)) = row {
            let post = Post {
                b,
                vigil: BodyId(vigil),
                bell: BodyId(bell),
                now,
                elapsed,
            };
            if !installed {
                Box::pin(self.warfare_install(post)).await?;
                return Ok(false);
            }
            if !ready {
                Box::pin(self.warfare_vigil(post)).await?;
            }
            Box::pin(self.warfare_plan(post)).await?;
            if elapsed >= 12 * HOUR {
                self.bell_supply(post).await?;
            }
        }
        self.warfare_dispatch(b, now).await
    }
    // One stealable load, staged at Ash. Losing the hulls, the fuel, or the
    // receiving moon never produces another grant or another delivery order.
    async fn bell_supply(&self, p: Post) -> Result<()> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let source = p.key("bell-fuel");
        let ash: Option<Uuid> = sqlx::query_scalar(
            "SELECT d.body FROM s001_warfare_depots d
          JOIN bodies a ON (a.id,a.owner)=(d.body,$3)
          JOIN bodies m ON (m.id,m.owner)=($4,$3)
          WHERE (d.universe,d.epoch)=($1,$2) AND a.name='Ash Depot'
          AND (m.amounts->>'deuterium')::bigint<$5
          AND NOT EXISTS(SELECT FROM s001_warfare_orders WHERE source=$6)",
        )
        .bind(p.b.universe.0)
        .bind(p.b.epoch.0)
        .bind(p.b.player.0)
        .bind(p.bell.0)
        .bind(38 * PHALANX_COST_V1)
        .bind(source)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(id) = ash {
            let mut intent = p.flight(
                BodyId(id),
                command::Target(p.bell, p.b.player),
                Mission::Transport,
                &[(ShipType::LargeCargo, 4)],
            );
            intent.destination = MissionDestination::Body {
                id: p.bell,
                expected_kind: BodyKind::Moon,
                expected_owner: p.b.player,
            };
            intent.cargo.deuterium = 90_000 * SCALE;
            p.plan(
                &mut tx,
                Plan::new(source, "bell-fuel", BellOrder::Launch { intent }, p.now),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
    async fn warfare_dispatch(&self, b: Binding, now: i64) -> Result<bool> {
        let jobs = sqlx::query(
            "SELECT o.source,o.intent,o.task,o.due_at FROM s001_warfare_orders o
          WHERE (universe,epoch)=($1,$2) AND NOT rejected AND result IS NULL AND due_at<=$3+15000
          ORDER BY return_at NULLS LAST,due_at,source LIMIT 12",
        )
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(now)
        .fetch_all(&self.pool)
        .await?;
        let urgent = !jobs.is_empty();
        for job in jobs {
            if job.try_get::<i64, _>("due_at")? > now {
                continue;
            }
            let source: Uuid = job.try_get("source")?;
            let intent: BellOrder = serde_json::from_value(job.try_get("intent")?)?;
            let result =
                Box::pin(self.opening_order(b.universe, b.epoch, "recruiter", source, intent))
                    .await;
            let mut reason = None;
            let id = match result {
                Ok(receipt) => match receipt.status {
                    ReceiptStatus::Pending => continue,
                    ReceiptStatus::Rejected { code } => {
                        reason = Some(format!("{code:?}"));
                        None
                    }
                    ReceiptStatus::Committed { result_ids, .. } => Some(
                        result_ids
                            .first()
                            .ok_or("missing order receipt")?
                            .parse::<Uuid>()?,
                    ),
                },
                Err(err) if refusal(&err) => {
                    reason = Some(format!("{err:?}"));
                    None
                }
                Err(err) => return Err(err),
            };
            let mut tx = self.begin_tx(&self.pool).await?;
            let task: &str = job.try_get("task")?;
            let launched: Option<i64> = sqlx::query_scalar(
                "UPDATE s001_warfare_orders SET result=$2,refusal=$3,rejected=$2 IS NULL,
                launched_at=(SELECT (data->>'launched_at')::bigint FROM mission_fleets WHERE id=$2),
                processed=$2 IS NULL OR task IN ('raid','intercept','reinforce','dock','bell-fuel')
              WHERE source=$1 AND result IS NULL AND NOT rejected RETURNING launched_at",
            )
            .bind(source)
            .bind(id)
            .bind(reason)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
            if task == "reinforce"
                && launched.is_some()
                && sqlx::query(
                    "UPDATE s001_warfare SET announced=false WHERE (universe,epoch)=($1,$2)
                   AND announced IS NULL AND s001_warfare_active($1,$2)",
                )
                .bind(b.universe.0)
                .bind(b.epoch.0)
                .execute(&mut *tx)
                .await?
                .rows_affected()
                    == 1
                && self
                    .opening_radio(
                        &mut tx,
                        b,
                        "You can keep the metal over Vigil. We kept the flight logs.".into(),
                    )
                    .await?
            {
                sqlx::query(
                    "UPDATE s001_warfare SET announced=true WHERE (universe,epoch)=($1,$2)",
                )
                .bind(b.universe.0)
                .bind(b.epoch.0)
                .execute(&mut *tx)
                .await?;
            }
            tx.commit().await?;
        }
        Ok(urgent)
    }
}
pub(crate) fn refusal(err: &WorldEditError) -> bool {
    matches!(
        err.downcast_ref::<ServiceError>(),
        Some(ServiceError::GameRejected(_) | ServiceError::NotFound)
    ) || matches!(
        err.downcast_ref::<StoreError>(),
        Some(StoreError::GameRejected(_) | StoreError::NotFound)
    )
}

// A stop racing an admission serializes on the same schedule row. Previously
// admitted commands are recovered by bound_receipt without re-entering here.
pub(crate) async fn authorize(
    tx: &mut Tx<'_>,
    b: Binding,
    source: Uuid,
) -> std::result::Result<(), StoreError> {
    let at = crate::ordering::now(tx).await?;
    let allowed:Option<bool>=sqlx::query_scalar("SELECT NOT w.stopped AND s001_warfare_active($1,$2)
        AND (o.task NOT IN ('raid','intercept','dock') OR NOT EXISTS(
          SELECT FROM s001_lighthouse_attempts a WHERE (a.universe,a.epoch,a.planet)=($1,$2,o.target)
          AND a.ended_at IS NULL AND s001_lighthouse_active($1,$2)))
        AND NOT o.rejected AND $4 BETWEEN o.due_at AND o.expires
        AND (o.task NOT IN ('sweep','yard','home','intercept','bell-fuel') OR EXISTS(SELECT FROM bodies WHERE universe=$1 AND id=v.bell AND owner=v.recruiter))
        AND (o.task IN ('reinforce','bell-fuel') OR NOT EXISTS(SELECT FROM alliance_memberships a WHERE (a.universe,a.epoch,a.alliance,a.player)=($1,$2,v.alliance,o.player)))
        FROM s001_warfare_orders o JOIN s001_warfare w USING(universe,epoch) JOIN s001_opening_bell v USING(universe,epoch)
        WHERE (o.universe,o.epoch,o.source)=($1,$2,$3) FOR SHARE OF w")
        .bind(b.universe.0).bind(b.epoch.0).bind(source).bind(at).fetch_optional(&mut **tx).await.map_err(db_error)?;
    if allowed == Some(true) && sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT FROM s001_warfare_orders o
            LEFT JOIN s001_warfare_leads l ON (o.universe,o.epoch,o.evidence)=(l.universe,l.epoch,l.report)
            LEFT JOIN s001_warfare_orders scan ON l.report=scan.result
            WHERE o.source=$1 AND (o.task IN ('yard','home','dock','dock-probe') OR scan.task='home'))")
            .bind(source).fetch_one(&mut **tx).await.map_err(db_error)? {
        let open:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM s001_keel_gate WHERE (universe,epoch)=($1,$2) AND freight_open)")
            .bind(b.universe.0).bind(b.epoch.0).fetch_one(&mut **tx).await.map_err(db_error)?;
        if !open{return Err(StoreError::GameRejected(GameError::QuoteChanged))}
    }
    if allowed == Some(false) {
        return Err(StoreError::GameRejected(GameError::QuoteChanged));
    }
    Ok(())
}
