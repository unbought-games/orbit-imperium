//! Resolved transfers and their causal links. A quote, launch, failed delivery,
//! fuel refund, or a recalled deployment does not transfer cargo to its target.
use super::earning::{Grant, observe};
use super::is_military;
use crate::{StoreError, db_error, ordering::Tx};
use orbit_engine::*;
use serde_json::{Value, json};
use uuid::Uuid;

mod arrivals;
mod colonies;

pub(super) async fn capture(
    tx: &mut Tx<'_>,
    input: &OrderedInput,
    state: &GameState,
    change: &ChangeSet,
    rules: &Ruleset,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    for report in &change.reports {
        if report.kind == ReportKind::Delivered
            && let Some(fleet) = state.fleets.get(&report.fleet)
            && let Some(target) = state.bodies.get(&report.target)
        {
            arrivals::Movement {
                report: report.id,
                fleet: fleet.id,
                owner: fleet.owner,
                from: fleet.origin,
                from_kind: state.bodies.get(&fleet.origin).map(|body| body.kind),
                from_coords: state.bodies.get(&fleet.origin).map(|body| body.coordinates),
                target: target.id,
                target_kind: target.kind,
                target_coords: target.coordinates,
                recipient: target.owner,
                cargo: report.cargo,
                ships: &fleet.ships,
                transport: true,
                redirected: false,
                speed_percent: None,
            }
            .apply(tx, input, grants)
            .await?;
        }
    }
    let (Some(before), Some(after)) = (&state.world, &change.world) else {
        return colonies::mine_completion(tx, input, state, change, grants).await;
    };
    if let Input::Command(Command::World {
        action: WorldAction::RecallMission { fleet },
    }) = &input.payload
        && let (Some(prior), Some(now)) = (
            before.records.fleets.get(fleet),
            after.records.fleets.get(fleet),
        )
        && prior.leg == MissionLeg::Outbound
        && prior.intent.mission == Mission::Attack
        && now.return_reason == Some(MissionReturnReason::VoluntaryRecall)
    {
        let evidence = json!({"fleet":fleet,"input":input.id});
        grants.push(Grant::new(now.owner, "change-of-plans", evidence));
        if let MissionDestination::Body { expected_owner, .. } = prior.intent.destination
            && expected_owner != prior.owner
        {
            observe(
                tx,
                input,
                "attack-recall",
                prior.owner,
                fleet.0,
                json!({"recipient":expected_owner}),
            )
            .await?;
        }
    }
    for fleet in after
        .records
        .fleets
        .values()
        .filter(|f| f.leg == MissionLeg::Outbound && !before.records.fleets.contains_key(&f.id))
    {
        record_launch(tx, input, state, fleet, rules).await?;
    }
    for report in after
        .records
        .reports
        .values()
        .filter(|r| r.event == input.id && !before.records.reports.contains_key(&r.id))
    {
        let Some(fleet_id) = report.fleet else {
            continue;
        };
        let Some(fleet) = before.records.fleets.get(&fleet_id) else {
            continue;
        };
        match report.kind.as_str() {
            "Delivered" | "Deployed" => {
                if let Some(movement) = arrivals::Movement::from_fleet(state, report, fleet) {
                    movement.apply(tx, input, grants).await?;
                }
            }
            "Combat" => colonies::contacts(tx, input, grants).await?,
            "Returned" if fleet.intent.mission == Mission::Transport => {
                let delivery:Option<Uuid>=sqlx::query_scalar("SELECT input FROM achievement_observations
                    WHERE universe=$1 AND epoch=$2 AND kind='cargo-arrival' AND player=$3 AND object=$4
                        AND facts->>'redirected'='true'")
                    .bind(input.universe.0).bind(input.epoch.0).bind(fleet.owner.0).bind(fleet_id.0)
                    .fetch_optional(&mut **tx).await.map_err(db_error)?;
                if let Some(receipt) = delivery {
                    grants.push(Grant::new(
                        fleet.owner,
                        "all-the-way-home",
                        json!({"delivery":receipt,"return_report":report.id,"fleet":fleet_id}),
                    ));
                }
            }
            _ => {}
        }
    }
    for abandonment in after
        .records
        .abandonments
        .values()
        .filter(|v| v.input == input.id && !before.records.abandonments.contains_key(&v.body))
    {
        if let Some(genesis) = before.records.colonies.get(&abandonment.body) {
            colonies::abandoned(tx, input, abandonment, genesis, grants).await?;
        }
    }
    colonies::mine_completion(tx, input, state, change, grants).await
}

async fn record_launch(
    tx: &mut Tx<'_>,
    input: &OrderedInput,
    state: &GameState,
    fleet: &MissionFleet,
    rules: &Ruleset,
) -> Result<(), StoreError> {
    let MissionDestination::Body {
        id: target,
        expected_owner,
        ..
    } = fleet.intent.destination
    else {
        return Ok(());
    };
    let origin = fleet.intent.origin;
    if fleet.intent.mission == Mission::Attack && expected_owner != fleet.owner {
        let military: i128 = fleet
            .ships
            .iter()
            .filter(|s| s.owner == fleet.owner && is_military(s.ship_type))
            .map(|s| i128::from(s.count))
            .sum();
        observe(
            tx,
            input,
            "raid-launch",
            fleet.owner,
            fleet.id.0,
            json!({"origin":origin,"target":target,"at_least_100_military":military>=100}),
        )
        .await?;
    }
    if fleet.intent.mission == Mission::Deploy
        && fleet.cargo.values().iter().all(|&n| n > 0)
        && state
            .coverage
            .inventory_owners
            .contains(&(origin, fleet.owner))
    {
        let mobile = mobile_inventory(state, origin, fleet.owner, rules)
            .map_err(|_| StoreError::CorruptData)?;
        let entire = mobile
            .iter()
            .filter(|s| s.count > 0 && s.ship_type != ShipType::SolarSatellite)
            .all(|stock| fleet.ships.iter().any(|s| s == stock));
        if entire {
            observe(
                tx,
                input,
                "full-deployment",
                fleet.owner,
                fleet.id.0,
                json!({"origin":origin,"target":target}),
            )
            .await?;
        }
    }
    Ok(())
}
