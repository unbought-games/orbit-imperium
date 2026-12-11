//! A shortage is observed on departure. A threatened garrison keeps the upper
//! bound on each original stack still docked after subsequent legal movements.
//! Reaching zero proves every original hull left even if new ships also arrived.
use super::{battles::roster::Unit, earning::Grant};
use crate::{StoreError, db_error, ordering::Tx};
use orbit_engine::*;
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

type Hulls = BTreeMap<ShipType, i64>;
type HullSnapshot = sqlx::types::Json<Hulls>;
type TrackedGarrison = (Uuid, bool, Timestamp, HullSnapshot, HullSnapshot);

async fn mobile(
    tx: &mut Tx<'_>,
    body: BodyId,
    owner: PlayerId,
    r: &Ruleset,
) -> Result<Hulls, StoreError> {
    let rows:Vec<(sqlx::types::Json<ManufacturedItem>,i64)>=sqlx::query_as("SELECT item,count FROM inventories WHERE body=$1 AND owner=$2 AND item->>'kind'='Ship' AND count>0")
        .bind(body.0).bind(owner.0).fetch_all(&mut **tx).await.map_err(db_error)?;
    Ok(rows
        .into_iter()
        .filter_map(|(item, n)| match item.0 {
            ManufacturedItem::Ship(ship)
                if r.artifact.catalog.iter().any(|entry| {
                    entry.key == CatalogKey::Ship(ship) && entry.mobile && entry.enabled
                }) =>
            {
                Some((ship, n))
            }
            _ => None,
        })
        .collect())
}

async fn cheapest_deployment(
    tx: &mut Tx<'_>,
    r: &Ruleset,
    body: &Body,
    research: &ResearchLevels,
    hulls: &Hulls,
) -> Result<Option<i64>, StoreError> {
    let destinations:Vec<(Uuid,String,i32,i32,i32)>=sqlx::query_as("SELECT id,kind,galaxy,system,position FROM bodies WHERE universe=$1 AND owner=$2 AND id<>$3")
        .bind(body.universe.0).bind(body.owner.0).bind(body.id.0).fetch_all(&mut **tx).await.map_err(db_error)?;
    let ships: Vec<_> = hulls
        .iter()
        .map(|(&ship_type, &count)| ManifestStack {
            owner: body.owner,
            ship_type,
            count,
        })
        .collect();
    let mut minimum = None;
    for (id, kind, galaxy, system, position) in destinations {
        let target = Coordinates {
            galaxy: galaxy as u32,
            system: system as u32,
            position: position as u32,
        };
        let intent = FleetIntent {
            origin: body.id,
            destination: MissionDestination::Body {
                id: BodyId(id),
                expected_kind: if kind == "Moon" {
                    BodyKind::Moon
                } else {
                    BodyKind::Planet
                },
                expected_owner: body.owner,
            },
            mission: Mission::Deploy,
            ships: ships.clone(),
            cargo: Resources::default(),
            speed_percent: 10,
            attack_group: None,
            cargo_fill: None,
            hold_hours: None,
        };
        if let Ok(quote) = fleet_terms(&intent, body.coordinates, target, research, r) {
            minimum = Some(minimum.map_or(quote.fuel, |old: i64| old.min(quote.fuel)));
        }
    }
    Ok(minimum)
}

async fn departure(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    c: &ChangeSet,
    r: &Ruleset,
    f: &MissionFleet,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    if !matches!(f.intent.mission, Mission::Transport | Mission::Deploy) || f.cargo.deuterium <= 0 {
        return Ok(());
    }
    let Some(body) = c.bodies.iter().find(|b| b.id == f.intent.origin) else {
        return Ok(());
    };
    let Some(research) = s.research.get(&f.owner) else {
        return Ok(());
    };
    let hulls = mobile(tx, body.id, f.owner, r).await?;
    if hulls.is_empty() {
        return Ok(());
    }
    let Some(fuel) = cheapest_deployment(tx, r, body, research, &hulls).await? else {
        return Ok(());
    };
    if body.checkpoint.amounts.deuterium >= fuel {
        return Ok(());
    }
    grants.push(Grant::new(f.owner,"we-have-no-gas",json!({"body":body.id,"departure":i.id,"fuel_left":body.checkpoint.amounts.deuterium,"minimum_fuel":fuel,"ships":hulls})));
    let already_earned:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM empire_profiles p JOIN achievement_earnings e
        ON (e.profile,e.universe,e.epoch)=(p.profile,p.universe,p.epoch) WHERE p.player=$1 AND e.achievement_id='running-on-borrowed-time')")
        .bind(f.owner.0).fetch_one(&mut **tx).await.map_err(db_error)?;
    if already_earned {
        return Ok(());
    }
    // Before any enemy has launched, a fresh shortage supersedes the previous
    // unthreatened snapshot at the same dock.
    sqlx::query("DELETE FROM achievement_shortages WHERE body=$1 AND cardinality(attacks)=0")
        .bind(body.id.0)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    sqlx::query("UPDATE achievement_shortages SET accepting=false WHERE body=$1 AND accepting")
        .bind(body.id.0)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    sqlx::query("INSERT INTO achievement_shortages(id,body,player,ships,remaining,started_at,minimum_fuel) VALUES($1,$2,$3,$4,$4,$5,$6)")
        .bind(i.id.0).bind(body.id.0).bind(f.owner.0).bind(sqlx::types::Json(hulls)).bind(i.at).bind(fuel)
        .execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

async fn threat(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    r: &Ruleset,
    f: &MissionFleet,
) -> Result<(), StoreError> {
    let MissionDestination::Body {
        id, expected_owner, ..
    } = f.intent.destination
    else {
        return Ok(());
    };
    if f.intent.mission != Mission::Attack || expected_owner == f.owner {
        return Ok(());
    }
    let candidate:Option<(Uuid,sqlx::types::Json<Hulls>)>=sqlx::query_as(
        "SELECT id,ships FROM achievement_shortages WHERE body=$1 AND player=$2 AND accepting FOR UPDATE")
        .bind(id.0).bind(expected_owner.0).fetch_optional(&mut **tx).await.map_err(db_error)?;
    let Some((id_key, hulls)) = candidate else {
        return Ok(());
    };
    let (Some(body), Some(research)) = (s.bodies.get(&id), s.research.get(&expected_owner)) else {
        return Ok(());
    };
    let cost = cheapest_deployment(tx, r, body, research, &hulls).await?;
    if cost.is_some_and(|cost| {
        settle_production(s, body, i.at, r).is_ok_and(|stock| stock.amounts.deuterium < cost)
    }) {
        sqlx::query(
            "UPDATE achievement_shortages SET attacks=array_append(attacks,$1) WHERE id=$2",
        )
        .bind(f.id.0)
        .bind(id_key)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    } else {
        stop_accepting(tx, id_key).await?;
    }
    Ok(())
}

async fn stop_accepting(tx: &mut Tx<'_>, id: Uuid) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM achievement_shortages WHERE id=$1 AND cardinality(attacks)=0")
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    sqlx::query("UPDATE achievement_shortages SET accepting=false WHERE id=$1 AND accepting")
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(())
}

// For an open shortage, a resource credit or passive production can restore
// enough fuel before it is spent again. Check both sides of every change that
// can alter the price, the destinations, or the observed stock.
async fn relief(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    c: &ChangeSet,
    r: &Ruleset,
) -> Result<(), StoreError> {
    let bodies: Vec<_> = c.bodies.iter().map(|b| b.id.0).collect();
    let mut owners: BTreeSet<_> = c.research.iter().map(|v| v.owner.0).collect();
    owners.extend(
        c.bodies
            .iter()
            .filter(|b| !s.bodies.contains_key(&b.id))
            .map(|b| b.owner.0),
    );
    if let (Some(before), Some(after)) = (&s.world, &c.world) {
        owners.extend(
            after
                .records
                .abandonments
                .values()
                .filter(|v| !before.records.abandonments.contains_key(&v.body))
                .map(|v| v.owner.0),
        );
        owners.extend(
            after
                .records
                .destroyed_moons
                .values()
                .filter(|v| !before.records.destroyed_moons.contains_key(&v.body))
                .map(|v| v.owner.0),
        );
    }
    if bodies.is_empty() && owners.is_empty() {
        return Ok(());
    }
    let rows:Vec<(Uuid,Uuid,i64,sqlx::types::Json<Hulls>)>=sqlx::query_as("SELECT id,body,minimum_fuel,ships FROM achievement_shortages WHERE accepting AND (body=ANY($1) OR player=ANY($2)) ORDER BY id FOR UPDATE")
        .bind(bodies).bind(owners.iter().copied().collect::<Vec<_>>()).fetch_all(&mut **tx).await.map_err(db_error)?;
    for (id, body, previous, hulls) in rows {
        let Some(original) = s.bodies.get(&BodyId(body)) else {
            continue;
        };
        let Ok(settled) = settle_production(s, original, i.at, r) else {
            stop_accepting(tx, id).await?;
            continue;
        };
        if settled.amounts.deuterium >= previous {
            stop_accepting(tx, id).await?;
            continue;
        }
        let current = c.bodies.iter().find(|v| v.id == original.id);
        let available = current.map_or(settled.amounts.deuterium, |b| {
            b.checkpoint.amounts.deuterium
        });
        let mut cost = Some(previous);
        if owners.contains(&original.owner.0) {
            let research = c
                .research
                .iter()
                .find(|r| r.owner == original.owner)
                .or_else(|| s.research.get(&original.owner));
            cost = if let Some(research) = research {
                cheapest_deployment(tx, r, original, research, &hulls).await?
            } else {
                None
            };
        }
        match cost {
            Some(n) if n > available && n != previous => {
                sqlx::query("UPDATE achievement_shortages SET minimum_fuel=$2 WHERE id=$1")
                    .bind(id)
                    .bind(n)
                    .execute(&mut **tx)
                    .await
                    .map_err(db_error)?;
            }
            Some(n) if n > available => {}
            _ => stop_accepting(tx, id).await?,
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum InventoryChange {
    Escape,
    PossibleReturn,
    Separate,
    Loss,
}

/// Conservatively bound how many of the original hulls might still be
/// present. Docking can reintroduce escaped hulls. A new build cannot.
fn update_stack(
    original: i64,
    left: i64,
    old: i64,
    new: i64,
    change: InventoryChange,
) -> Option<i64> {
    match change {
        InventoryChange::Escape if new < old => Some(left.min(new)),
        InventoryChange::PossibleReturn if new > old => {
            Some(original.min(left.saturating_add(new - old)))
        }
        InventoryChange::Loss if new < old && left > 0 => None,
        _ => Some(left),
    }
}

async fn movements(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    c: &ChangeSet,
) -> Result<(), StoreError> {
    let docks: BTreeSet<_> = c
        .inventories
        .iter()
        .filter(
            |new| matches!(new.item,ManufacturedItem::Ship(ship) if ship!=ShipType::SolarSatellite),
        )
        .map(|n| (n.body, n.owner))
        .collect();
    for (body, player) in docks {
        let rows:Vec<TrackedGarrison>=sqlx::query_as(
            "SELECT id,accepting,started_at,ships,remaining FROM achievement_shortages WHERE body=$1 AND player=$2 ORDER BY id FOR UPDATE")
            .bind(body.0).bind(player.0).fetch_all(&mut **tx).await.map_err(db_error)?;
        if rows.is_empty() {
            continue;
        }
        let origin = matches!((&i.actor,&i.payload),(Actor::Player(p),Input::Command(Command::World{action:WorldAction::LaunchFleet{intent,..}})) if *p==player && intent.origin==body)
            || matches!((&i.actor,&i.payload),(Actor::Player(p),Input::Command(Command::World{action:WorldAction::JumpShips{intent,..}})) if *p==player && intent.source==body);
        let jumped_in = matches!((&i.actor,&i.payload),(Actor::Player(p),Input::Command(Command::World{action:WorldAction::JumpShips{intent,..}})) if *p==player && intent.destination==body);
        let mut landed = None;
        if let (Some(before), Some(after)) = (&s.world, &c.world) {
            landed=after.records.fleets.values().filter(|f|f.owner==player && before.records.fleets.get(&f.id).is_some_and(|v|v.leg!=f.leg)
                && ((f.leg==MissionLeg::Returned && f.intent.origin==body)
                    || (f.leg==MissionLeg::Deployed && matches!(f.intent.destination,MissionDestination::Body{id,..} if id==body)))).map(|f|f.launched_at).max();
        }
        for (id, open, started, sqlx::types::Json(original), sqlx::types::Json(mut left)) in rows {
            let mut lost = false;
            let mut changed = false;
            let mut departed = false;
            for n in c
                .inventories
                .iter()
                .filter(|n| n.body == body && n.owner == player)
            {
                let ManufacturedItem::Ship(ship) = n.item else {
                    continue;
                };
                let Some(&initial) = original.get(&ship) else {
                    continue;
                };
                let old = s
                    .inventories
                    .iter()
                    .find(|v| (v.body, v.owner, v.item) == (body, player, n.item))
                    .map_or(0, |v| v.count);
                let outstanding = left.get(&ship).copied().unwrap_or(0);
                let change = if n.count < old {
                    if origin {
                        departed = true;
                        InventoryChange::Escape
                    } else {
                        InventoryChange::Loss
                    }
                } else if jumped_in || landed.is_some_and(|at| at >= started) {
                    InventoryChange::PossibleReturn
                } else {
                    InventoryChange::Separate
                };
                let Some(bound) = update_stack(initial, outstanding, old, n.count, change) else {
                    lost = true;
                    break;
                };
                if bound != outstanding {
                    changed = true;
                    if bound == 0 {
                        left.remove(&ship);
                    } else {
                        left.insert(ship, bound);
                    }
                }
            }
            if lost {
                sqlx::query("DELETE FROM achievement_shortages WHERE id=$1")
                    .bind(id)
                    .execute(&mut **tx)
                    .await
                    .map_err(db_error)?;
            } else {
                if open && departed {
                    stop_accepting(tx, id).await?;
                }
                if changed {
                    sqlx::query("UPDATE achievement_shortages SET remaining=$2 WHERE id=$1")
                        .bind(id)
                        .bind(sqlx::types::Json(left))
                        .execute(&mut **tx)
                        .await
                        .map_err(db_error)?;
                }
            }
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct Roster {
    owner: PlayerId,
    origin: BattleOrigin,
    side: BattleSide,
    technology: [u32; 3],
    units: Vec<Unit>,
}

fn wiped_out(
    i: &OrderedInput,
    r: &Ruleset,
    body: BodyId,
    owner: PlayerId,
    hulls: &Hulls,
    participants: &[Roster],
    secret: &[u8; 32],
) -> bool {
    let Some(world) = &r.artifact.world else {
        return false;
    };
    let attack_count: i128 = participants
        .iter()
        .filter(|p| p.side == BattleSide::Attacker)
        .flat_map(|p| &p.units)
        .map(|u| i128::from(u.count))
        .sum();
    if attack_count == 1
        && participants
            .iter()
            .filter(|p| p.side == BattleSide::Attacker)
            .flat_map(|p| &p.units)
            .any(|u| u.item == ManufacturedItem::Ship(ShipType::LightFighter))
    {
        return false;
    }
    let Some(defense) = participants
        .iter()
        .find(|p| p.owner == owner && p.origin == BattleOrigin::Stationed(body))
    else {
        return false;
    };
    let mut battle = BattleInput {
        encounter_id: i.id,
        at: i.at,
        target: body,
        rules_hash: r.hash.clone(),
        participants: participants
            .iter()
            .map(|p| BattleParticipant {
                owner: p.owner,
                origin: p.origin,
                side: p.side,
                technology: p.technology,
                units: p.units.iter().map(|u| (u.item, u.count)).collect(),
            })
            .collect(),
    };
    // Model the evacuated ships as a separate defending origin so surviving
    // stationed or holding ships cannot be credited to the stranded group.
    let contingent = BattleOrigin::Fleet(FleetId(derived_id(i.id, "achievement:fuel-escape")));
    battle.participants.push(BattleParticipant {
        owner,
        origin: contingent,
        side: BattleSide::Defender,
        technology: defense.technology,
        units: hulls
            .iter()
            .map(|(s, n)| (ManufacturedItem::Ship(*s), *n))
            .collect(),
    });
    let Ok(mut rng) = RandomStream::new(secret, i.universe, i.epoch, i.id, "battle") else {
        return false;
    };
    resolve_battle(&battle, &world.combat, &mut rng).is_ok_and(|result| {
        result
            .survivors
            .iter()
            .find(|p| p.origin == contingent)
            .is_some_and(|p| p.units.is_empty())
    })
}

async fn impact(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    r: &Ruleset,
    report: &MissionReport,
    before: &WorldFacts,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    let Some(f) = report.fleet.and_then(|id| before.records.fleets.get(&id)) else {
        return Ok(());
    };
    let MissionDestination::Body {
        id: body,
        expected_owner: owner,
        ..
    } = f.intent.destination
    else {
        return Ok(());
    };
    let Some(payload) = report
        .payloads
        .get(&owner)
        .filter(|p| p["kind"] == "Combat")
    else {
        return Ok(());
    };
    let Some(roster) = payload["participants"].as_array() else {
        return Ok(());
    };
    let attackers: Vec<_> = roster
        .iter()
        .filter(|p| p["side"] == "Attacker")
        .filter_map(|p| p["origin"]["Fleet"].as_str()?.parse::<Uuid>().ok())
        .collect();
    let rows:Vec<(Uuid,sqlx::types::Json<Hulls>)>=sqlx::query_as("SELECT DISTINCT ON (ships) id,ships FROM achievement_shortages q WHERE body=$1 AND player=$2 AND remaining='{}'::jsonb AND attacks && $3
        AND NOT EXISTS(SELECT FROM empire_profiles p JOIN achievement_earnings e ON (e.profile,e.universe,e.epoch)=(p.profile,p.universe,p.epoch)
        WHERE p.player=q.player AND e.achievement_id='running-on-borrowed-time') ORDER BY ships,id")
        .bind(body.0).bind(owner.0).bind(&attackers).fetch_all(&mut **tx).await.map_err(db_error)?;
    if !rows.is_empty() {
        let participants: Vec<Roster> =
            Vec::deserialize(&payload["participants"]).map_err(|_| StoreError::CorruptData)?;
        for (id, hulls) in rows {
            if wiped_out(i, r, body, owner, &hulls, &participants, &before.secret) {
                grants.push(Grant::new(
                    owner,
                    "running-on-borrowed-time",
                    json!({"shortage":id,"body":body,"battle":report.id,"attackers":attackers}),
                ));
                sqlx::query("DELETE FROM achievement_shortages WHERE player=$1")
                    .bind(owner.0)
                    .execute(&mut **tx)
                    .await
                    .map_err(db_error)?;
                break;
            }
        }
    }
    Ok(())
}

pub(super) async fn capture(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    c: &ChangeSet,
    r: &Ruleset,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    relief(tx, i, s, c, r).await?;
    movements(tx, i, s, c).await?;
    let (Some(before), Some(after)) = (&s.world, &c.world) else {
        return Ok(());
    };
    for f in after.records.fleets.values() {
        if !before.records.fleets.contains_key(&f.id) && f.leg == MissionLeg::Outbound {
            departure(tx, i, s, c, r, f, grants).await?;
            threat(tx, i, s, r, f).await?;
        }
    }
    for report in after
        .records
        .reports
        .values()
        .filter(|p| p.kind == "Combat" && !before.records.reports.contains_key(&p.id))
    {
        impact(tx, i, r, report, before, grants).await?;
    }
    let ended: Vec<_> = after
        .records
        .fleets
        .values()
        .filter(|f| {
            f.leg != MissionLeg::Outbound
                && f.intent.mission == Mission::Attack
                && before
                    .records
                    .fleets
                    .get(&f.id)
                    .is_some_and(|old| old.leg == MissionLeg::Outbound)
        })
        .map(|f| f.id.0)
        .collect();
    if !ended.is_empty() {
        let touched:Vec<Uuid>=sqlx::query_scalar("UPDATE achievement_shortages SET attacks=ARRAY(SELECT unnest(attacks) EXCEPT SELECT unnest($1::uuid[])) WHERE attacks && $1 RETURNING id")
            .bind(ended).fetch_all(&mut **tx).await.map_err(db_error)?;
        sqlx::query("DELETE FROM achievement_shortages WHERE id=ANY($1) AND NOT accepting AND cardinality(attacks)=0")
            .bind(touched).execute(&mut **tx).await.map_err(db_error)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_returning_escape_can_be_destroyed_or_escape_again_but_a_new_build_is_independent() {
        assert_eq!(
            update_stack(10, 10, 10, 0, InventoryChange::Escape),
            Some(0)
        );
        assert_eq!(
            update_stack(10, 0, 0, 50, InventoryChange::Separate),
            Some(0)
        );
        let returned = update_stack(10, 0, 50, 58, InventoryChange::PossibleReturn).unwrap();
        assert_eq!(returned, 8);
        assert_eq!(
            update_stack(10, returned, 58, 50, InventoryChange::Loss),
            None
        );
        assert_eq!(
            update_stack(10, returned, 58, 50, InventoryChange::Escape),
            Some(8)
        );
        assert_eq!(
            update_stack(10, returned, 58, 0, InventoryChange::Escape),
            Some(0)
        );
    }
}
