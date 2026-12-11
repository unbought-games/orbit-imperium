use super::earning::{Grant, observe};
use super::is_military;
use crate::{StoreError, db_error, ordering::Tx};
use orbit_engine::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use uuid::Uuid;

pub(in crate::achievements) mod roster;
mod salvage;
use roster::*;

pub(super) async fn capture(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    c: &ChangeSet,
    r: &Ruleset,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    for batch in &c.manufacturing_batches {
        if batch.item == ManufacturedItem::Ship(ShipType::Battleship)
            && s.manufacturing_batches
                .get(&batch.id)
                .is_some_and(|old| old.completed_prefix < batch.completed_prefix)
            && let Some(loss) =
                prior_observation(tx, i, batch.owner, "battleship-lost", None).await?
        {
            grants.push(Grant::new(
                batch.owner,
                "recovery-plan",
                json!({"battle":loss,"batch":batch.id}),
            ));
        }
    }
    let (Some(before), Some(after)) = (&s.world, &c.world) else {
        return Ok(());
    };
    let old = &before.records;
    let new = &after.records;
    for report in new
        .reports
        .values()
        .filter(|p| p.event == i.id && !old.reports.contains_key(&p.id))
    {
        let Some(fleet) = report.fleet.and_then(|id| old.fleets.get(&id)) else {
            continue;
        };
        match report.kind.as_str() {
            "Combat" => {
                let MissionDestination::Body {
                    id, expected_owner, ..
                } = fleet.intent.destination
                else {
                    continue;
                };
                if let Some(battle) = report
                    .payloads
                    .get(&expected_owner)
                    .filter(|p| p["kind"] == "Combat")
                {
                    let primary = match i.payload {
                        Input::Event(ScheduledEvent::AttackGroupDue { group, .. }) => old
                            .attack_groups
                            .get(&group)
                            .and_then(|g| old.fleets.get(&g.initiator))
                            .filter(|f| f.leg == MissionLeg::Outbound)
                            .map_or(fleet.owner, |f| f.owner),
                        _ => fleet.owner,
                    };
                    battle_rules(
                        tx,
                        i,
                        battle,
                        report,
                        id,
                        expected_owner,
                        primary,
                        fleet.destination_coordinates,
                        old,
                        new,
                        r,
                        grants,
                    )
                    .await?;
                }
            }
            "SiteEncounter" => site_rules(tx, i, report, fleet, new, grants).await?,
            "Harvested" => salvage::harvest(tx, i, report, fleet, old, new, grants).await?,
            "Returned"
                if fleet.leg == MissionLeg::Returning
                    && new
                        .fleets
                        .get(&fleet.id)
                        .is_some_and(|f| f.leg == MissionLeg::Returned)
                    && matches!(&fleet.ships[..],[stack] if stack.owner==fleet.owner && stack.ship_type==ShipType::SmallCargo && stack.count==1) =>
            {
                if let Some(battle) =
                    prior_observation(tx, i, fleet.owner, "sole-cargo-survived", Some(fleet.id.0))
                        .await?
                {
                    grants.push(Grant::new(
                        fleet.owner,
                        "sole-cargo",
                        json!({"battle":battle,"return_report":report.id,"fleet":fleet.id}),
                    ));
                }
            }
            _ => {}
        }
    }
    for field in new
        .debris
        .values()
        .filter(|f| f.total() == 0 && old.debris.get(&f.id).is_some_and(|old| old.total() > 0))
    {
        salvage::cleared(tx, i, field.id, grants).await?;
    }
    Ok(())
}

async fn prior_observation(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    player: PlayerId,
    kind: &str,
    object: Option<Uuid>,
) -> Result<Option<Uuid>, StoreError> {
    sqlx::query_scalar("SELECT input FROM achievement_observations WHERE universe=$1 AND epoch=$2 AND player=$3 AND kind=$4 AND ($5::uuid IS NULL OR object=$5) AND (at_ms,phase,sequence)<($6,$7,$8) LIMIT 1")
        .bind(i.universe.0).bind(i.epoch.0).bind(player.0).bind(kind).bind(object).bind(i.at).bind(i.phase).bind(i.sequence).fetch_optional(&mut **tx).await.map_err(db_error)
}

async fn fleet_rules(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    report: ReportId,
    origin: &Origin,
    survivors: &[Origin],
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    let BattleOrigin::Fleet(fleet) = origin.origin else {
        return Ok(());
    };
    let evidence = json!({"report":report,"fleet":fleet});
    if has(&origin.units, ShipType::Bomber) && has(&origin.units, ShipType::Destroyer) {
        grants.push(Grant::new(
            origin.owner,
            "demolition-crew",
            evidence.clone(),
        ));
    }
    if survivors.iter().any(|p| {
        p.origin == origin.origin && p.owner == origin.owner && sole_pair(&origin.units, &p.units)
    }) {
        observe(
            tx,
            i,
            "sole-cargo-survived",
            origin.owner,
            fleet.0,
            evidence,
        )
        .await?;
    }
    Ok(())
}

struct Fight<'a> {
    report: ReportId,
    body: BodyId,
    owner: PlayerId,
    attackers: &'a BTreeMap<PlayerId, Forces>,
    defenders: &'a BTreeMap<PlayerId, Forces>,
    attack: Forces,
    defense: Forces,
    outcome: BattleOutcome,
}

impl Fight<'_> {
    #[allow(clippy::too_many_arguments)]
    async fn participant(
        &self,
        tx: &mut Tx<'_>,
        i: &OrderedInput,
        player: PlayerId,
        side: BattleSide,
        initial: &Forces,
        loss: &Forces,
        grants: &mut Vec<Grant>,
    ) -> Result<(), StoreError> {
        let attacking = side == BattleSide::Attacker;
        let victory = match side {
            BattleSide::Attacker => self.outcome == BattleOutcome::AttackerVictory,
            BattleSide::Defender => self.outcome == BattleOutcome::DefenderVictory,
        };
        let assisting = !attacking && player != self.owner;
        let grouped = attacking && self.attackers.len() >= 2;
        let sizable_defense = self.defense.sizable();
        let evidence = json!({"report":self.report,"target":self.body});
        let rules = [
            (
                "clean-sweep",
                attacking && victory && sizable_defense && loss.ships == 0,
            ),
            ("plus-one", grouped),
            (
                "we-brought-friends",
                grouped
                    && victory
                    && sizable_defense
                    && self
                        .attackers
                        .values()
                        .filter(|n| n.military >= 100)
                        .count()
                        >= 3,
            ),
            (
                "fire-drill",
                !attacking && player == self.owner && initial.armed(),
            ),
            (
                "still-here",
                !attacking && victory && self.attack.military >= 100 && loss.ships > 0,
            ),
            (
                "against-the-odds",
                !attacking
                    && victory
                    && self.defenders.values().filter(|n| n.armed()).count() == 1
                    && self.attack.military >= 1000
                    && initial.military > 0
                    && initial.military < self.attack.military,
            ),
            (
                "standing-guard",
                assisting && initial.military >= 100 && self.attack.military >= 100,
            ),
            (
                "cover-charge",
                assisting && victory && self.attack.military >= 100 && loss.military >= 100,
            ),
        ];
        for (rule, earned) in rules {
            if earned {
                grants.push(Grant::new(player, rule, evidence.clone()));
            }
        }
        if loss.battleships > 0 {
            observe(
                tx,
                i,
                "battleship-lost",
                player,
                self.body.0,
                evidence.clone(),
            )
            .await?;
        }
        let opponents = if attacking {
            self.defenders
        } else {
            self.attackers
        };
        let opponents: Vec<_> = opponents.iter().filter(|(_, n)| n.armed()).collect();
        let strong_opponents: Vec<_> = opponents
            .iter()
            .filter(|(_, n)| n.military >= 100)
            .map(|(id, _)| **id)
            .collect();
        let defeated = match self.outcome {
            BattleOutcome::AttackerVictory => !attacking,
            BattleOutcome::DefenderVictory => attacking,
            _ => false,
        };
        let defeated_by: Vec<_> = opponents
            .iter()
            .filter(|_| defeated)
            .map(|(id, _)| **id)
            .collect();
        let helped = assisting && initial.military >= 100 && self.attack.military >= 1000;
        let history = json!({
            "strong_attackers":if !attacking && initial.armed(){strong_opponents.as_slice()}else{&[]},
            "strong_opponents":if initial.military>=100 {strong_opponents.as_slice()}else{&[]},
            "defeated_by":defeated_by,
            "lost_attacking_military":if attacking {loss.military} else {0},
            "helped_player":helped.then_some(self.owner),
        });
        // A defense may include holding fleets. Return Fire concerns attacking
        // the former attacker's own body, not merely a third party they defend.
        let strong_attack = attacking && initial.military >= 100;
        let qualifying_win = attacking && victory && sizable_defense;
        let teamed = grouped && strong_attack && sizable_defense;
        if strong_attack || qualifying_win || (grouped && victory) || teamed || helped {
            let teammates: Vec<_> = self
                .attackers
                .keys()
                .filter(|p| **p != player)
                .map(ToString::to_string)
                .collect();
            let strong_teammates: Vec<_> = self
                .attackers
                .iter()
                .filter(|(p, n)| **p != player && n.military >= 100)
                .map(|(p, _)| p.to_string())
                .collect();
            let matches: Vec<(String, Uuid)> = sqlx::query_as(include_str!("battles/history.sql"))
                .bind(i.universe.0)
                .bind(i.epoch.0)
                .bind(player.0)
                .bind(i.at)
                .bind(i.phase)
                .bind(i.sequence)
                .bind(self.body.0)
                .bind(strong_attack)
                .bind(vec![self.owner.to_string()])
                .bind(qualifying_win)
                .bind(grouped && victory)
                .bind(teammates)
                .bind(teamed)
                .bind(strong_teammates)
                .bind(helped)
                .bind(self.owner.to_string())
                .fetch_all(&mut **tx)
                .await
                .map_err(db_error)?;
            for (rule, prior) in matches {
                grants.push(Grant::new(
                    player,
                    rule,
                    json!({"report":self.report,"prior_battle":prior}),
                ));
            }
        }
        if initial.armed() {
            observe(tx, i, "combat-history", player, self.body.0, history).await?;
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
async fn battle_rules(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    payload: &Value,
    report: &MissionReport,
    target: BodyId,
    owner: PlayerId,
    primary: PlayerId,
    coordinates: Coordinates,
    old: &WorldRecords,
    new: &WorldRecords,
    r: &Ruleset,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    let (Some(starts), Some(losses), Some(survivors), Ok(outcome)) = (
        origins(&payload["participants"]),
        origins(&payload["gross_losses"]),
        origins(&payload["survivors"]),
        serde::Deserialize::deserialize(&payload["outcome"]),
    ) else {
        return Ok(());
    };
    let attackers = by_player(&starts, BattleSide::Attacker);
    let defenders = by_player(&starts, BattleSide::Defender);
    let fight = Fight {
        report: report.id,
        body: target,
        owner,
        attackers: &attackers,
        defenders: &defenders,
        attack: totals(&starts, BattleSide::Attacker),
        defense: totals(&starts, BattleSide::Defender),
        outcome,
    };
    let mut fleets = Vec::new();
    for origin in starts.iter().filter(|p| p.side == BattleSide::Attacker) {
        fleet_rules(tx, i, report.id, origin, &survivors, grants).await?;
        if let BattleOrigin::Fleet(id) = origin.origin
            && let Some(f) = old.fleets.get(&id)
        {
            let mut n = Forces::default();
            n.add(&origin.units);
            let launch_military: i64 = f
                .terms
                .intent
                .ships
                .iter()
                .filter(|s| s.owner == f.owner && is_military(s.ship_type))
                .map(|s| s.count)
                .sum();
            fleets.push(json!({"id":id,"owner":origin.owner,"origin":f.terms.intent.origin,"origin_coordinates":f.origin_coordinates,
                "mission":f.intent.mission,"military":n.military,"launch_military":launch_military,"launched_at":f.launched_at}));
        }
    }
    let mut lost_ships = Vec::new();
    let mut ship_participants = Vec::new();
    let mut combatants = Vec::new();
    for (side, players) in [
        (BattleSide::Attacker, &attackers),
        (BattleSide::Defender, &defenders),
    ] {
        let lost = by_player(&losses, side);
        for (&player, force) in players {
            let empty = Forces::default();
            let loss = lost.get(&player).unwrap_or(&empty);
            if loss.ships > 0 {
                lost_ships.push(player);
            }
            if force.armed() {
                combatants.push(player);
            }
            if force.ships > 0 {
                ship_participants.push(player);
            }
            fight
                .participant(tx, i, player, side, force, loss, grants)
                .await?;
        }
    }
    let participants = |m: &BTreeMap<PlayerId, Forces>| {
        m.iter()
            .filter(|(_, v)| v.armed())
            .map(|(p, _)| p)
            .copied()
            .collect::<Vec<_>>()
    };
    observe(tx,i,"pvp-battle",primary,target.0,json!({
        "report":report.id,"primary_defender":owner,"attackers":participants(&attackers),"defenders":participants(&defenders),
        "ship_participants":ship_participants,"lost_ships":lost_ships,"fleets":fleets,"target_coordinates":coordinates
    })).await?;
    // Top-ups leave the original field's creator and clock intact.
    if let Some(field) = new
        .debris
        .values()
        .find(|f| f.coordinates == coordinates && f.total() > 0)
        && old.debris.get(&field.id).is_none_or(|v| v.total() == 0)
    {
        let source = json!({"report":report.id,"participants":ship_participants,"combatants":combatants,"losses":lost_ships});
        observe(tx, i, "battle-opened-field", primary, field.id.0, source).await?;
    }
    if primary != owner
        && report
            .fleet
            .and_then(|id| old.fleets.get(&id))
            .is_some_and(|f| f.intent.mission == Mission::Attack)
        && payload["moon_creation"].is_object()
        && r.artifact
            .world
            .as_ref()
            .is_some_and(|w| moonshot(&losses, &w.combat))
    {
        for (player, rule) in [
            (primary, "some-assembly-included"),
            (owner, "delivery-attempted"),
        ] {
            grants.push(Grant::new(
                player,
                rule,
                json!({"report":report.id,"target":target}),
            ));
        }
    }
    Ok(())
}

async fn site_rules(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    report: &MissionReport,
    f: &MissionFleet,
    w: &WorldRecords,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    let MissionDestination::Site { selection } = f.intent.destination else {
        return Ok(());
    };
    let battle = w.mission_sites.get(&selection.id).and_then(|site| {
        site.events
            .iter()
            .rev()
            .take_while(|e| e.cause.input == i.id)
            .find_map(|e| match &e.kind {
                SiteEventKind::EncounterResolved {
                    reference, battle, ..
                } if reference.fleet == f.id => Some(battle),
                _ => None,
            })
    });
    let Some(b) = battle else { return Ok(()) };
    let units = |origin, side, units: &[(ManufacturedItem, i64)]| Origin {
        origin,
        side,
        owner: f.owner,
        units: units
            .iter()
            .map(|&(item, count)| Unit { item, count })
            .collect(),
    };
    let Some(enter) = b
        .participants
        .iter()
        .find(|p| p.origin == BattleOrigin::Fleet(f.id))
    else {
        return Ok(());
    };
    let start = units(enter.origin, enter.side, &enter.units);
    let survivors: Vec<_> = b
        .survivors
        .iter()
        .filter(|p| p.origin == start.origin)
        .map(|p| units(p.origin, p.side, &p.units))
        .collect();
    fleet_rules(tx, i, report.id, &start, &survivors, grants).await?;
    let mut defense = Forces::default();
    for p in b
        .participants
        .iter()
        .filter(|p| p.side == BattleSide::Defender)
    {
        defense.add(&units(p.origin, p.side, &p.units).units);
    }
    let mut loss = Forces::default();
    for p in b.destroyed.iter().filter(|p| p.origin == start.origin) {
        loss.add(&units(p.origin, p.side, &p.units).units);
    }
    let proof = json!({"report":report.id,"site":selection.id});
    if b.outcome == BattleOutcome::AttackerVictory && defense.sizable() && loss.ships == 0 {
        grants.push(Grant::new(f.owner, "clean-sweep", proof.clone()));
    }
    if b.outcome == BattleOutcome::AttackerVictory
        && defense.sizable()
        && let Some(prior) =
            prior_observation(tx, i, f.owner, "site-attacking-loss", Some(selection.id.0)).await?
    {
        grants.push(Grant::new(
            f.owner,
            "twice-shy",
            json!({"report":report.id,"prior_battle":prior}),
        ));
    }
    if loss.military >= 100 {
        observe(
            tx,
            i,
            "site-attacking-loss",
            f.owner,
            selection.id.0,
            proof.clone(),
        )
        .await?;
    }
    if loss.battleships > 0 {
        observe(tx, i, "battleship-lost", f.owner, selection.id.0, proof).await?;
    }
    Ok(())
}
