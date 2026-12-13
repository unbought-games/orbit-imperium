//! Sunday settlement. The field, recipient and flight come from committed game facts.
use crate::{db_error, ordering::Tx};
use orbit_application::{Binding, StoreError};
use orbit_engine::*;
use serde_json::{Value, json};

mod briefing;
pub(crate) mod chart;
mod hunt;
pub(crate) mod seed;
mod tender;

fn positive(value: &Value) -> bool {
    ["metal", "crystal", "deuterium"].iter().any(|key| {
        value[key]
            .as_str()
            .and_then(|s| s.parse::<i64>().ok())
            .is_some_and(|n| n > 0)
    })
}

pub(super) async fn capture(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    world: &WorldFacts,
    changes: &WorldChanges,
    report: &MissionReport,
) -> Result<(), StoreError> {
    let Some(f) = report.fleet.and_then(|id| changes.records.fleets.get(&id)) else {
        return Ok(());
    };
    if let Some(angle) = s001::survey_angle(&f.intent)
        && report.kind == "Returned"
    {
        return chart::settle(tx, i, f, report.id, angle).await;
    }
    match (report.kind.as_str(), &f.intent.destination) {
        ("Harvested", MissionDestination::Debris { field_identity, .. }) => {
            let field = changes
                .records
                .debris
                .get(field_identity)
                .ok_or(StoreError::CorruptData)?;
            let harvested = &report
                .payloads
                .get(&f.owner)
                .ok_or(StoreError::CorruptData)?["harvested"];
            if !positive(harvested) {
                return Ok(());
            }
            // A private, restorable draw keyed only by this captain and field.
            let key = InputId(derived_id(InputId(field_identity.0), &f.owner.to_string()));
            let mut rng = RandomStream::new(&world.secret, i.universe, i.epoch, key, "salvage")
                .map_err(|_| StoreError::CorruptData)?;
            let ticket = rng.read_byte().map_err(|_| StoreError::CorruptData)?;
            let artifact = match ticket {
                0..=15 => Some("bearing"),
                16..=31 => Some("tile"),
                32..=47 => Some("reel"),
                _ => None,
            };
            let inserted = sqlx::query("INSERT INTO s001_salvage_recoveries(universe,epoch,field,player,fleet,harvest_report,harvested,discovered_at,artifact)
                SELECT universe,epoch,field,$4,$5,$6,$7,$8,$9 FROM s001_salvage_fields
                WHERE (universe,epoch,field)=($1,$2,$3) AND generation=$10 AND s001_opening_beat($1,$2)='salvage'
                AND NOT EXISTS(SELECT FROM bot_participation WHERE universe=$1 AND player=$4)
                AND NOT EXISTS(SELECT FROM s001_opening_actors WHERE universe=$1 AND epoch=$2 AND player=$4)
                ON CONFLICT DO NOTHING")
                .bind(i.universe.0).bind(i.epoch.0).bind(field_identity.0).bind(f.owner.0).bind(f.id.0)
                .bind(report.id.0).bind(harvested).bind(i.at).bind(artifact).bind(field.generation)
                .execute(&mut **tx).await.map_err(db_error)?.rows_affected();
            if inserted == 1 {
                sqlx::query("INSERT INTO s001_salvage_buoys SELECT universe,epoch,$4,$5 FROM s001_salvage_fields
                    WHERE (universe,epoch,field)=($1,$2,$3) AND buoy IS NOT NULL ON CONFLICT DO NOTHING")
                    .bind(i.universe.0).bind(i.epoch.0).bind(field_identity.0).bind(f.owner.0).bind(report.id.0)
                    .execute(&mut **tx).await.map_err(db_error)?;
            }
        }
        ("Returned", MissionDestination::Debris { .. }) if f.leg == MissionLeg::Returned => {
            // Complete an accepted recovery even if the operator closes future waves.
            sqlx::query(
                "UPDATE s001_salvage_recoveries SET return_report=$5,returned_at=$6
                WHERE (universe,epoch,player,fleet)=($1,$2,$3,$4) AND return_report IS NULL",
            )
            .bind(i.universe.0)
            .bind(i.epoch.0)
            .bind(f.owner.0)
            .bind(f.id.0)
            .bind(report.id.0)
            .bind(i.at)
            .execute(&mut **tx)
            .await
            .map_err(db_error)?;
        }
        ("Combat", MissionDestination::Body { id, .. }) => {
            hunt::capture(tx, i, changes, report, *id).await?
        }
        _ => {}
    }
    Ok(())
}

pub(super) async fn annotate(
    tx: &mut Tx<'_>,
    b: Binding,
    report: &MissionReport,
    payload: &mut Value,
) -> Result<(), StoreError> {
    if !matches!(report.kind.as_str(), "Returned" | "Harvested") {
        return Ok(());
    }
    if report.kind == "Returned" && payload["destination"]["type"] == "EmptyPosition" {
        let route:Option<Value>=sqlx::query_scalar("SELECT jsonb_build_object('angle',s.angle,'observed_at',s.observation_at,'completed',s.completed,
            'fixes',COALESCE((SELECT jsonb_agg(angle ORDER BY angle) FROM s001_salvage_fixes WHERE fleet=s.fleet),'[]'),
            'tile',CASE WHEN tile IS NULL THEN NULL WHEN r.used_source=s.fleet THEN 'used' ELSE 'returned' END)
            FROM s001_salvage_surveys s LEFT JOIN s001_salvage_recoveries r ON r.harvest_report=s.tile
            WHERE (s.universe,s.epoch,s.player,s.report)=($1,$2,$3,$4)")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(report.id.0).fetch_optional(&mut **tx).await.map_err(db_error)?;
        if let Some(route) = route {
            payload["route_observation"] = route;
        }
    }
    let result: Option<(Option<Value>, Option<String>)> = sqlx::query_as(
        "SELECT CASE WHEN buoy.report=$4 THEN f.buoy END,r.artifact
        FROM s001_salvage_recoveries r JOIN s001_salvage_fields f USING(universe,epoch,field)
        LEFT JOIN s001_salvage_buoys buoy ON buoy.report=r.harvest_report
        WHERE (r.universe,r.epoch,r.player)=($1,$2,$3) AND $4 IN(r.harvest_report,r.return_report)",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(b.player.0)
    .bind(report.id.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?;
    if let Some((buoy, artifact)) = result {
        payload["salvage"] = json!({"buoy":buoy,"artifact":artifact});
    }
    Ok(())
}

pub(super) async fn sky(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
) -> Result<Option<orbit_engine::s001::SalvageSky>, StoreError> {
    let window:Option<i32>=sqlx::query_scalar("SELECT (1+2*((s001_opening_now(o.rehearsal_ms)-o.salvage_ms)/1800000%2))::int
        FROM s001_salvage s JOIN s001_opening o USING(universe,epoch) WHERE (s.universe,s.epoch)=($1,$2) AND s001_opening_beat($1,$2)='salvage'")
        .bind(u.0).bind(e.0).fetch_optional(&mut **tx).await.map_err(db_error)?;
    let Some(angle) = window else { return Ok(None) };
    Ok(Some(orbit_engine::s001::SalvageSky {
        first_angle: angle as u32,
    }))
}
