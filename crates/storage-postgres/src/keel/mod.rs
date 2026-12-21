//! The yard is an ordinary target. Only the disposition of its stock is special.
use crate::{
    PgStore, db_error,
    ordering::{Tx, decode, now},
};
use orbit_application::*;
use orbit_engine::*;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;

mod ark;
pub(crate) use ark::credit_bell;
mod control;
pub(crate) mod crew;
mod shifts;
const KEYS: [&str; 3] = ["metal", "crystal", "deuterium"];

fn amounts(v: &Value) -> Resources {
    Resources::from_values(KEYS.map(|key| v[key].as_i64().unwrap_or_default()))
}
fn remaining(bill: Resources, dock: Resources, installed: Resources) -> Resources {
    let mut result = bill.values();
    for (n, (d, i)) in result
        .iter_mut()
        .zip(dock.values().into_iter().zip(installed.values()))
    {
        *n = (*n - d - i).max(0);
    }
    Resources::from_values(result)
}

pub(crate) async fn facts(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    owners: &[Uuid],
) -> Result<Option<s001::Yard>, StoreError> {
    if !owners.contains(&s001::civilian(u, e).0) {
        return Ok(None);
    }
    let Some(row) = sqlx::query(
        "SELECT planet,freight_open,s001_ark_capacity(bill) bill,battery,dock,installed,sponsored,batch,
        ARRAY(SELECT player FROM s001_opening_actors WHERE (universe,epoch)=($1,$2)
        UNION SELECT player FROM bot_participation WHERE universe=$1 AND player=ANY($3)) excluded
        FROM s001_keel_stock WHERE (universe,epoch)=($1,$2)",
    )
    .bind(u.0)
    .bind(e.0)
    .bind(owners)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?
    else {
        return Ok(None);
    };
    let battery = amounts(&row.get("battery"));
    let donated = amounts(&row.get("sponsored"));
    let ordered = row.get::<Option<Uuid>, _>("batch").is_some();
    Ok(Some(s001::Yard {
        planet: BodyId(row.get("planet")),
        open: row.get("freight_open"),
        ark: remaining(
            amounts(&row.get::<Option<Value>, _>("bill").unwrap_or_default()),
            amounts(&row.get("dock")),
            amounts(&row.get("installed")),
        ),
        defenses: if ordered {
            Resources::default()
        } else {
            remaining(battery, donated, Resources::default())
        },
        funded: (!ordered && donated == battery).then_some(battery),
        excluded: row
            .get::<Vec<Uuid>, _>("excluded")
            .into_iter()
            .map(PlayerId)
            .collect(),
    }))
}

pub(crate) async fn capture(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    world: &WorldFacts,
    c: &WorldChanges,
    report: &MissionReport,
) -> Result<(), StoreError> {
    let Some(y) = &world.keel else { return Ok(()) };
    let Some(f) = report.fleet.and_then(|id| c.records.fleets.get(&id)) else {
        return Ok(());
    };
    if !matches!(f.intent.destination,MissionDestination::Body{id,..} if id==y.planet) {
        return Ok(());
    }
    let owner = s001::civilian(i.universe, i.epoch);
    match report.kind.as_str() {
        "Delivered" => {
            let receipt = &report
                .payloads
                .get(&f.owner)
                .ok_or(StoreError::CorruptData)?["keel"];
            let purpose = receipt["purpose"].as_str().ok_or(StoreError::CorruptData)?;
            sqlx::query(
                "INSERT INTO s001_keel_deliveries VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
            )
            .bind(i.universe.0)
            .bind(i.epoch.0)
            .bind(f.id.0)
            .bind(f.owner.0)
            .bind(y.planet.0)
            .bind(i.at)
            .bind(purpose)
            .bind(&receipt["accepted"])
            .bind(&receipt["returned"])
            .bind(report.id.0)
            .bind(receipt["shift"].as_i64())
            .execute(&mut **tx)
            .await
            .map_err(db_error)?;
            sqlx::query(
                "INSERT INTO s001_keel_lots(fleet,resource,waiting)
                SELECT $1,key,value::bigint FROM jsonb_each_text($2) WHERE value::bigint>0",
            )
            .bind(f.id.0)
            .bind(&receipt["accepted"])
            .execute(&mut **tx)
            .await
            .map_err(db_error)?;
            sqlx::query("SELECT s001_keel_record($1,$2,$3,$4,'keel.dock',$5,$6,$7)")
                .bind(i.universe.0)
                .bind(i.epoch.0)
                .bind(f.id.0)
                .bind(f.owner.0)
                .bind(i.at)
                .bind(y.planet.0)
                .bind(receipt)
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
        }
        "Combat" => {
            let detail = report.payloads.get(&owner).ok_or(StoreError::CorruptData)?;
            let mut loot = Resources::default().values();
            for (value, key) in loot.iter_mut().zip(KEYS) {
                *value = detail["loot"][key]
                    .as_str()
                    .and_then(|s| s.parse::<i64>().ok())
                    .ok_or(StoreError::CorruptData)?
                    / SCALE;
            }
            let loot = Resources::from_values(loot);
            // Largest remainders, ties broken in arrival order. One resource
            // pool includes both unpaid defense orders and uninstalled hull.
            sqlx::query(include_str!("raid.sql"))
                .bind(i.universe.0)
                .bind(i.epoch.0)
                .bind(json!(loot))
                .bind(report.id.0)
                .bind(i.at)
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
            sqlx::query("SELECT s001_keel_record($1,$2,$3,(p->>'owner')::uuid,
                CASE p->>'side' WHEN 'Defender' THEN 'keel.hold' ELSE 'keel.raid' END,$4,$5,
                jsonb_build_object('outcome',$6::jsonb,'dock_loss',$7::jsonb,'leader',(p->>'owner')::uuid=$9))
                FROM jsonb_array_elements($8) p WHERE (p->>'owner')::uuid<>$10")
                .bind(i.universe.0).bind(i.epoch.0).bind(report.id.0).bind(i.at).bind(y.planet.0)
                .bind(&detail["outcome"]).bind(json!(loot)).bind(&detail["participants"]).bind(f.owner.0).bind(owner.0)
                .execute(&mut **tx).await.map_err(db_error)?;
        }
        _ => {}
    }
    Ok(())
}

// Update only the sender's private receipt. A shared report remains the
// original unloading observation, with no access to later contributions.
pub(crate) async fn annotate(
    tx: &mut Tx<'_>,
    b: Binding,
    id: ReportId,
    payload: &mut Value,
) -> Result<(), StoreError> {
    if let Some((waiting, used)) = sqlx::query_as::<_, (Value, Value)>(
        "SELECT jsonb_object_agg(resource,waiting),jsonb_object_agg(resource,installed)
        FROM s001_keel_deliveries d JOIN s001_keel_lots USING(fleet)
        WHERE (d.universe,d.epoch,d.player,d.report)=($1,$2,$3,$4) GROUP BY fleet",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(b.player.0)
    .bind(id.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?
    {
        payload["keel"]["waiting"] = waiting;
        payload["keel"]["used"] = used;
    }
    Ok(())
}

// Preserve affiliation when a captain commits ships, even if they recall
// or change sides before the next encounter. Never expose manifest details
// through the public yard view.
pub(crate) async fn launch(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    y: &s001::Yard,
    f: &MissionFleet,
) -> Result<(), StoreError> {
    if !matches!(f.intent.destination,MissionDestination::Body{id,..} if id==y.planet) {
        return Ok(());
    }
    let role = match f.intent.mission {
        Mission::Transport if f.intent.keel_defenses => "keel.launch.battery",
        Mission::Transport => "keel.launch.ark",
        Mission::Hold => "keel.launch.hold",
        Mission::Attack => "keel.launch.raid",
        _ => return Ok(()),
    };
    let effect = json!({"ships":f.ships,"cargo":s001::whole(f.cargo),"group":f.intent.attack_group,"hold_hours":f.intent.hold_hours});
    sqlx::query("SELECT s001_keel_record($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(i.universe.0)
        .bind(i.epoch.0)
        .bind(f.id.0)
        .bind(f.owner.0)
        .bind(role)
        .bind(i.at)
        .bind(y.planet.0)
        .bind(effect)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(())
}
