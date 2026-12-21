//! S001. The only foreknowledge used by the watch is industrial production.
//! Fleet admission, flight, recall, combat and research stay with the game.
use crate::{
    PgStore, db_error,
    opening_bell::{self, BellOrder},
    ordering::{Tx, now},
};
use orbit_application::*;
use orbit_engine::*;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
mod anchorage;
mod power;
mod scene;
mod station;
mod watch;
pub(crate) use scene::{briefing, capture};
type Db<T> = std::result::Result<T, StoreError>;
type Result<T> = std::result::Result<T, WorldEditError>;

fn valid_window(dev: bool, start: i64, end: i64) -> bool {
    start >= 0 && start < end && (dev || (start >= 1_797_724_800_000 && end <= 1_798_675_200_000))
}

impl PgStore {
    pub async fn lighthouse_schedule(
        &self,
        u: UniverseId,
        e: Epoch,
        start: i64,
        end: i64,
        plan: Value,
    ) -> Result<()> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let dev = crate::opening_control::scope(&mut tx, u.0, e.0).await?;
        let formation = &plan["ships"];
        let patrol = plan["patrol"]
            .as_i64()
            .filter(|n| (2..=500).contains(n))
            .ok_or("expected 2 to 500 patrol battleships")?;
        let hulls = formation
            .as_object()
            .filter(|m| !m.is_empty())
            .ok_or("missing combat manifest")?;
        for (kind, count) in hulls {
            if !matches!(
                kind.as_str(),
                "LightFighter"
                    | "HeavyFighter"
                    | "Cruiser"
                    | "Battleship"
                    | "Bomber"
                    | "Battlecruiser"
                    | "Destroyer"
            ) || !count.as_i64().is_some_and(|n| (1..=20_000).contains(&n))
            {
                return Err("invalid combat manifest".into());
            }
        }
        if !valid_window(dev, start, end) {
            return Err(
                "expected a positive interval from December 20 through December 31 00:00 UTC"
                    .into(),
            );
        }
        // Retries may observe an already started opportunity, never replace it.
        let n=sqlx::query("INSERT INTO s001_lighthouse(universe,epoch,start_ms,end_ms,formation,patrol)
 SELECT $1,$2,$3,$4,$5,$6 FROM universes w JOIN s001_opening o ON (w.id,w.epoch)=(o.universe,o.epoch)
 JOIN s001_opening_bell v ON (v.universe,v.epoch)=(o.universe,o.epoch)
 WHERE (w.id,w.epoch)=($1,$2) AND o.salvage_ms<=$3
 AND ($7 OR EXISTS(SELECT FROM s001_lighthouse WHERE (universe,epoch)=($1,$2)) OR
 ($3>s001_opening_now(NULL) AND EXISTS(SELECT FROM s001_keel_gate k JOIN s001_mobilization m USING(universe,epoch)
 WHERE (k.universe,k.epoch)=($1,$2) AND freight_open AND NOT m.stopped AND NOT m.withheld AND m.start_ms<=$3)))
 ON CONFLICT(universe,epoch) DO UPDATE SET start_ms=EXCLUDED.start_ms
 WHERE (s001_lighthouse.start_ms,s001_lighthouse.end_ms,s001_lighthouse.formation,s001_lighthouse.patrol)=($3,$4,$5,$6) AND NOT s001_lighthouse.stopped")
 .bind(u.0).bind(e.0).bind(start).bind(end).bind(formation).bind(patrol).bind(dev).execute(&mut *tx).await?.rows_affected();
        if n != 1 {
            return Err("check epoch, Bell, salvage time and immutable Lighthouse schedule".into());
        }
        tx.commit().await?;
        Ok(())
    }
    pub async fn lighthouse_stop(&self, u: UniverseId, e: Epoch) -> Result<()> {
        sqlx::query("UPDATE s001_lighthouse SET stopped=true WHERE (universe,epoch)=($1,$2)")
            .bind(u.0)
            .bind(e.0)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
    pub async fn lighthouse_status(&self, u: UniverseId, e: Epoch) -> Result<Value> {
        Ok(sqlx::query_scalar("SELECT jsonb_build_object('active',s001_lighthouse_active($1,$2),'schedule',to_jsonb(w),
 'base',(SELECT jsonb_build_array(galaxy,system,position) FROM bodies WHERE id=w.base),
 'outpost',(SELECT jsonb_build_array(galaxy,system,position) FROM bodies WHERE id=w.outpost),
 'scouts',(SELECT jsonb_object_agg(item->>'id',count) FROM inventories WHERE body=w.outpost),
 'battles',(SELECT count(*) FROM s001_anchorage_battles WHERE (universe,epoch)=($1,$2)),
 'inventory',(SELECT jsonb_object_agg(item->>'id',count) FROM inventories WHERE body=w.base),
 'attempts',(SELECT jsonb_agg(to_jsonb(a)) FROM s001_lighthouse_attempts a WHERE (a.universe,a.epoch)=($1,$2)),
 'flights',(SELECT jsonb_agg(jsonb_build_object('id',o.result,'attack',o.attack,'rejected',o.rejected,'leg',f.data->>'leg','due',f.data->'due_at'))
 FROM s001_lighthouse_orders o JOIN s001_lighthouse_attempts a ON a.id=o.attempt LEFT JOIN mission_fleets f ON f.id=o.result WHERE (a.universe,a.epoch)=($1,$2)))
 FROM universes u LEFT JOIN s001_lighthouse w ON (w.universe,w.epoch)=(u.id,u.epoch) WHERE (u.id,u.epoch)=($1,$2)").bind(u.0).bind(e.0).fetch_one(&self.pool).await?)
    }
    pub(crate) async fn lighthouse_due(&self) -> Result<()> {
        let jobs:Vec<(Uuid,Uuid)>=sqlx::query_as("SELECT universe,epoch FROM s001_lighthouse w WHERE s001_lighthouse_active(universe,epoch)
 OR EXISTS(SELECT FROM s001_lighthouse_orders o JOIN s001_lighthouse_attempts a ON a.id=o.attempt WHERE (a.universe,a.epoch)=(w.universe,w.epoch) AND o.result IS NULL AND NOT o.rejected) ORDER BY universe,epoch")
 .fetch_all(&self.pool).await?;
        // A failed placement cannot starve other worlds. Report the first
        // failure only after every due universe has had its turn.
        let mut result = Ok(());
        for (u, e) in jobs {
            result = result.and(Box::pin(self.advance_lighthouse(UniverseId(u), Epoch(e))).await);
        }
        result
    }
}

async fn supply(tx: &mut Tx<'_>, b: Binding, planet: Uuid, id: Uuid, n: i64, at: i64) -> Db<()> {
    if n<=0||!sqlx::query_scalar::<_,bool>("SELECT to_regprocedure('s001_order_supply(uuid,uuid,uuid,uuid,uuid,boolean,bigint,bigint)') IS NOT NULL").fetch_one(&mut **tx).await.map_err(db_error)?{return Ok(())}
    sqlx::query("SELECT s001_order_supply($1,$2,$3,$4,$5,EXISTS(SELECT FROM s001_lighthouse_attempts WHERE (universe,epoch)=($1,$2) AND report IS NOT NULL AND (summary->>'gross')::bigint<300000) AND EXISTS(SELECT FROM s001_supply WHERE (universe,epoch)=($1,$2) AND NOT rebuild AND delivered_at IS NOT NULL),$6,$7)")
 .bind(b.universe.0).bind(b.epoch.0).bind(id).bind(b.player.0).bind(planet).bind(n).bind(at).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

pub(crate) async fn action(
    tx: &mut Tx<'_>,
    b: Binding,
    planet: Uuid,
    previous: Option<Uuid>,
    order: ArrayOrder,
) -> Db<()> {
    let (u, e, p) = (b.universe.0, b.epoch.0, b.player.0);
    let at = now(tx).await?;
    sqlx::query("SELECT FROM s001_lighthouse WHERE (universe,epoch)=($1,$2) AND s001_lighthouse_active($1,$2) FOR UPDATE")
 .bind(u).bind(e).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::Conflict)?;
    let eligible:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM s001_lighthouse_worlds WHERE (universe,epoch,planet,player)=($1,$2,$3,$4) AND lab AND NOT earned AND NOT sons)")
 .bind(u).bind(e).bind(planet).bind(p).fetch_one(&mut **tx).await.map_err(db_error)?;
    let latest:Option<(Uuid,bool,bool)>=sqlx::query_as("SELECT id,ended_at IS NULL,published FROM s001_lighthouse_attempts WHERE (universe,epoch,planet,player)=($1,$2,$3,$4) ORDER BY started_at DESC,id DESC LIMIT 1 FOR UPDATE")
 .bind(u).bind(e).bind(planet).bind(p).fetch_optional(&mut **tx).await.map_err(db_error)?;
    if latest.map(|r| r.0) != previous {
        return Err(StoreError::Conflict);
    }
    match order {
        ArrayOrder::Volunteer if eligible => {
            let power = power::read(tx, b.universe, b.epoch, b.player, BodyId(planet), at).await?;
            let n = power
                .missing
                .filter(|&m| m > 0)
                .ok_or(StoreError::Conflict)?;
            let id = if let Some((id, true, published)) = latest {
                if published {
                    return Ok(());
                }
                sqlx::query("UPDATE s001_lighthouse_attempts SET published=true WHERE id=$1")
                    .bind(id)
                    .execute(&mut **tx)
                    .await
                    .map_err(db_error)?;
                id
            } else {
                let id = Uuid::new_v4();
                sqlx::query("INSERT INTO s001_lighthouse_attempts(id,universe,epoch,planet,player,started_at,next_probe,published,batch) VALUES($1,$2,$3,$4,$5,$6,$6,true,$7)")
 .bind(id).bind(u).bind(e).bind(planet).bind(p).bind(at).bind(power.batch).execute(&mut **tx).await.map_err(db_error)?;
                id
            };
            supply(tx, b, planet, id, n - power.queued, at).await?;
        }
        ArrayOrder::Distress | ArrayOrder::Withdraw => {
            let share = matches!(order, ArrayOrder::Distress);
            let count=sqlx::query("UPDATE s001_lighthouse_attempts a SET published=$2,distress=$2 WHERE id=$1 AND ended_at IS NULL AND (NOT $2 OR EXISTS(SELECT FROM mission_fleets f WHERE f.id=a.strike AND f.data->>'leg'='Outbound'))")
 .bind(previous).bind(share).execute(&mut **tx).await.map_err(db_error)?.rows_affected();
            if count != 1 {
                return Err(StoreError::Conflict);
            }
        }
        _ => return Err(StoreError::Conflict),
    }
    Ok(())
}

pub(crate) async fn authorize(tx: &mut Tx<'_>, b: Binding, source: Uuid) -> Db<()> {
    let at = now(tx).await?;
    let allowed:Option<bool>=sqlx::query_scalar("SELECT s001_lighthouse_active(a.universe,a.epoch) AND NOT w.stopped AND NOT o.rejected AND o.expires>$4 AND a.ended_at IS NULL AND (NOT o.attack OR a.strike IS NULL)
 AND EXISTS(SELECT FROM s001_lighthouse_worlds x WHERE (x.universe,x.epoch,x.player,x.planet)=(a.universe,a.epoch,a.player,a.planet) AND lab AND NOT earned AND NOT sons)
 FROM s001_lighthouse_orders o JOIN s001_lighthouse_attempts a ON a.id=o.attempt JOIN s001_lighthouse w USING(universe,epoch)
 WHERE (a.universe,a.epoch,o.source)=($1,$2,$3) FOR SHARE OF w,a")
 .bind(b.universe.0).bind(b.epoch.0).bind(source).bind(at).fetch_optional(&mut **tx).await.map_err(db_error)?;
    if allowed == Some(false) {
        return Err(StoreError::GameRejected(GameError::QuoteChanged));
    }
    Ok(())
}

// Tie the incoming clock to the ordered launch, even if both controllers
// restart before the next receipt sweep. The ordinary fleet owns the ETA.
pub(crate) async fn record_launch(tx: &mut Tx<'_>, i: &OrderedInput, f: &MissionFleet) -> Db<()> {
    sqlx::query("UPDATE s001_lighthouse_attempts a SET strike=$2 FROM s001_lighthouse_orders o WHERE o.attempt=a.id AND o.admitted=$1 AND o.attack AND a.strike IS NULL")
 .bind(i.id.0).bind(f.id.0).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn production_accepts_remaining_december_starts_but_never_extends_the_watch() {
        let start = 1_797_724_800_000;
        let end = 1_798_675_200_000;
        assert!(valid_window(false, start, end));
        assert!(valid_window(false, start + 86_400_000, end));
        assert!(valid_window(false, end - 1, end));
        assert!(!valid_window(false, start - 1, end));
        assert!(!valid_window(false, start, end + 1));
        assert!(!valid_window(false, end, end));
    }
}
