//! Offline, read-only rehearsal. One JSON scenario per line. Keep owners and their technologies separate.
use orbit_engine::*;
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    io::{self, BufRead},
};
use uuid::Uuid;
#[derive(Deserialize)]
struct Force {
    tech: [u32; 3],
    ships: BTreeMap<ShipType, i64>,
    #[serde(default)]
    defenses: BTreeMap<DefenseId, i64>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Scenario {
    Battle {
        attackers: Vec<Force>,
        defenders: Vec<Force>,
        seeds: u32,
    },
    Watch(Vec<Force>),
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("timeline") {
        return timeline();
    }
    let rules = match std::env::args().nth(1) {
        Some(path) => {
            let rules: Ruleset = serde_json::from_reader(std::fs::File::open(path)?)?;
            rules.validate()?;
            rules
        }
        None => standard_signup_rules(UniverseProfile::signup(1, 100)?, 5)?,
    };
    let combat = &rules
        .artifact
        .world
        .as_ref()
        .ok_or("missing combat rules")?
        .combat;
    for line in io::stdin().lock().lines() {
        let (mut attackers, defenders, seeds) = match serde_json::from_str(&line?)? {
            Scenario::Battle {
                attackers,
                defenders,
                seeds,
            } => (attackers, defenders, seeds),
            Scenario::Watch(mut fleet) if fleet.len() > 1 => (vec![fleet.remove(0)], fleet, 5),
            _ => return Err("expected attackers and defenders".into()),
        };
        if attackers.is_empty() || defenders.is_empty() || seeds == 0 {
            return Err("empty rehearsal".into());
        }
        let split = attackers.len();
        attackers.extend(defenders);
        let target = BodyId(Uuid::from_u128(1));
        let input = BattleInput {
            target,
            encounter_id: InputId(Uuid::from_u128(2)),
            at: 0,
            rules_hash: rules.hash.clone(),
            participants: attackers
                .into_iter()
                .enumerate()
                .map(|(n, f)| {
                    let id = Uuid::from_u128(n as u128 + 10);
                    BattleParticipant {
                        owner: PlayerId(id),
                        technology: f.tech,
                        origin: if n == split {
                            BattleOrigin::Stationed(target)
                        } else {
                            BattleOrigin::Fleet(FleetId(id))
                        },
                        side: if n < split {
                            BattleSide::Attacker
                        } else {
                            BattleSide::Defender
                        },
                        units: f
                            .ships
                            .into_iter()
                            .map(|(s, n)| (ManufacturedItem::Ship(s), n))
                            .chain(
                                f.defenses
                                    .into_iter()
                                    .map(|(s, n)| (ManufacturedItem::Defense(s), n)),
                            )
                            .collect(),
                    }
                })
                .collect(),
        };
        for seed in 1..=seeds {
            let mut rng = RandomStream::new(
                &std::array::from_fn(|i| seed.to_le_bytes()[i % 4]),
                UniverseId::default(),
                Epoch::default(),
                input.encounter_id,
                "battle",
            )?;
            let result = resolve_battle(&input, combat, &mut rng)?;
            let debris = destroyed_ship_debris(&result.destroyed, combat)?;
            let mut losses = [[0i64; 3]; 2];
            for group in &result.destroyed {
                for (item, n) in &group.units {
                    let unit = combat
                        .units
                        .iter()
                        .find(|unit| unit.item == *item)
                        .ok_or("unknown unit")?;
                    for (total, cost) in losses[usize::from(group.side == BattleSide::Defender)]
                        .iter_mut()
                        .zip(unit.cost)
                    {
                        *total += cost * n;
                    }
                }
            }
            println!(
                "{}",
                serde_json::json!({"seed":seed,"outcome":result.outcome,"rounds":result.rounds.len(),"losses":losses,"debris":debris.values().map(|n|n/SCALE)})
            );
        }
    }
    Ok(())
}

fn timeline() -> Result<(), Box<dyn std::error::Error>> {
    let rules = standard_signup_rules(UniverseProfile::signup(1, 100)?, 5)?;
    let owner = PlayerId(Uuid::from_u128(101));
    let mut world = Body {
        name: None,
        id: BodyId(Uuid::from_u128(1)),
        universe: UniverseId::default(),
        owner,
        kind: BodyKind::Planet,
        coordinates: Coordinates {
            galaxy: 1,
            system: 1,
            position: 8,
        },
        fields: 163,
        max_temperature: 40,
        retained_capacity: None,
        checkpoint: ResourceCheckpoint {
            at: 0,
            amounts: Resources::default(),
            carry: Resources::default(),
        },
        levels: rules.building_keys().into_iter().map(|k| (k, 0)).collect(),
        revision: 0,
    };
    world.levels.insert(Building::Shipyard, 12);
    let mut tech = ResearchLevels {
        owner,
        levels: rules.research_keys().into_iter().map(|k| (k, 0)).collect(),
        revision: 0,
    };
    tech.levels.insert(ResearchId::HyperspaceDrive, 7);
    tech.levels.insert(ResearchId::HyperspaceTechnology, 6);
    tech.levels.insert(ResearchId::GravitonTechnology, 1);
    let ship = ShipType::Dreadnought;
    let intent = FleetIntent {
        keel_defenses: false,
        origin: world.id,
        destination: MissionDestination::Body {
            id: BodyId(Uuid::from_u128(2)),
            expected_kind: BodyKind::Moon,
            expected_owner: PlayerId(Uuid::from_u128(3)),
        },
        mission: Mission::DestroyMoon,
        ships: vec![ManifestStack {
            owner,
            ship_type: ship,
            count: 1,
        }],
        speed_percent: 100,
        cargo: Resources::default(),
        attack_group: None,
        hold_hours: None,
        cargo_fill: None,
    };
    let flight = fleet_terms(
        &intent,
        world.coordinates,
        Coordinates {
            galaxy: 1,
            system: 100,
            position: 8,
        },
        &tech,
        &rules,
    )?;
    let count = (300_000 * SCALE - 1) / solar_satellite_unit_energy(&world, &rules)? + 1;
    for level in 0..=3 {
        world.levels.insert(Building::NaniteFactory, level);
        let yard = manufacture_terms(&world, ManufacturedItem::Ship(ship), 1, &rules)?.duration();
        let build = manufacture_terms(
            &world,
            ManufacturedItem::Ship(ShipType::SolarSatellite),
            count,
            &rules,
        )?
        .duration()
            * count;
        println!(
            "Nanite {level}: {count} satellites {}s, hull {}s, flight {}s, two arrays + 1s research + hull + flight {}s",
            build / 1000,
            yard / 1000,
            flight.duration_ms / 1000,
            (2 * build + 1000 + yard + flight.duration_ms) / 1000
        );
    }
    Ok(())
}
