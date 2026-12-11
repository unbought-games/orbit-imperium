use super::{earning::Grant, is_military};
use crate::{StoreError, db_error, ordering::Tx};
use orbit_engine::*;
use serde_json::json;
use std::collections::BTreeSet;

pub(super) async fn capture(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    c: &ChangeSet,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    for batch in &c.manufacturing_batches {
        if batch.item == ManufacturedItem::Ship(ShipType::LightFighter)
            && s.manufacturing_batches
                .get(&batch.id)
                .is_some_and(|old| old.completed_prefix < batch.completed_prefix)
        {
            grants.push(Grant::new(
                batch.owner,
                "first-fighter",
                json!({"batch":batch.id,"input":i.id}),
            ));
        }
    }
    if let (
        Actor::Player(p),
        Input::Command(Command::World {
            action: WorldAction::JumpShips { intent, .. },
        }),
    ) = (i.actor, &i.payload)
    {
        grants.push(Grant::new(
            p,
            "through-the-looking-glass",
            json!({"from":intent.source,"to":intent.destination,"input":i.id}),
        ));
    }
    let mut touched = BTreeSet::new();
    for stack in &c.inventories {
        if matches!(stack.item,ManufacturedItem::Ship(ship) if ship!=ShipType::SolarSatellite) {
            let prior = s.inventories.iter().find(|old| {
                (old.owner, old.body, old.item) == (stack.owner, stack.body, stack.item)
            });
            if prior.map_or(0, |old| old.count) != stack.count {
                touched.insert((stack.body, stack.owner));
            }
        }
    }
    // Fighting also touches a garrison when every ship survives.
    if let (Some(before), Some(after)) = (&s.world, &c.world) {
        for report in after
            .records
            .reports
            .values()
            .filter(|r| r.kind == "Combat" && !before.records.reports.contains_key(&r.id))
        {
            if let Some(fleet) = report.fleet.and_then(|id| before.records.fleets.get(&id))
                && let MissionDestination::Body {
                    id, expected_owner, ..
                } = fleet.intent.destination
            {
                touched.insert((id, expected_owner));
            }
        }
    }
    for (body, owner) in touched {
        let counts:Vec<(String,i64)>=sqlx::query_as("SELECT i.item->>'id',i.count FROM inventories i JOIN bodies b ON b.id=i.body AND b.owner=i.owner WHERE i.body=$1 AND i.owner=$2 AND i.item->>'kind'='Ship' AND i.count>0")
            .bind(body.0).bind(owner.0).fetch_all(&mut **tx).await.map_err(db_error)?;
        let military: i128 = counts
            .into_iter()
            .filter(|(ship, _)| serde_json::from_value(json!(ship)).is_ok_and(is_military))
            .map(|(_, n)| i128::from(n))
            .sum();
        if military >= 1000 {
            sqlx::query("INSERT INTO achievement_docks(body,player,since_ms) VALUES($1,$2,$3) ON CONFLICT(body) DO UPDATE SET since_ms=excluded.since_ms,player=excluded.player")
                .bind(body.0).bind(owner.0).bind(i.at).execute(&mut **tx).await.map_err(db_error)?;
        } else {
            sqlx::query("DELETE FROM achievement_docks WHERE body=$1")
                .bind(body.0)
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
        }
    }
    if let (
        Actor::Player(p),
        Input::Command(Command::World {
            action:
                WorldAction::RecordForegroundPresence {
                    body: Some(body),
                    cause: PresenceCause::BodyVisit | PresenceCause::Login,
                    ..
                },
        }),
    ) = (i.actor, &i.payload)
    {
        let since: Option<i64> = sqlx::query_scalar(
            "SELECT since_ms FROM achievement_docks WHERE body=$1 AND player=$2 AND since_ms<=$3",
        )
        .bind(body.0)
        .bind(p.0)
        .bind(i.at - 86_400_000)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_error)?;
        if let Some(since) = since {
            grants.push(Grant::new(
                p,
                "parked-fleet",
                json!({"body":body,"docked_since":since,"visit":i.id}),
            ));
        }
    }
    Ok(())
}
