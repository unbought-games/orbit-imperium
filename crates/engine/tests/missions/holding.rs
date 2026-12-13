use super::*;
pub(super) fn ready() -> (GameState, Ruleset, PlayerId, BodyId, BodyId) {
    let (mut s, _, p, b, t) = fixture();
    let r = upgrade_standard_rules(&Ruleset::mvp_raids().unwrap()).unwrap();
    s.profile_hash = r.hash.clone();
    for body in s.bodies.values_mut() {
        for key in r.building_keys() {
            body.levels.entry(key).or_insert(0);
        }
    }
    for research in s.research.values_mut() {
        for key in r.research_keys() {
            research.levels.entry(key).or_insert(0);
        }
    }
    missiles::edit(
        &mut s,
        &r,
        t,
        9900,
        serde_json::json!({"op":"set","buildings":{"AllianceDepot":1},"resources":{"metal":1000000,"crystal":1000000,"deuterium":1000000}}),
    );
    let host = s.bodies[&t].owner;
    let w = s.world.as_mut().unwrap();
    w.holding_relationships = Some(HoldingRelationships {
        covered: w.covered_players.clone(),
        friends: BTreeSet::from([(p.min(host), p.max(host))]),
        ..Default::default()
    });
    w.covered_depot_sources = s.bodies.keys().copied().collect();
    (s, r, p, b, t)
}
pub(super) fn hold(s: &GameState, p: PlayerId, b: BodyId, t: BodyId, hours: u32) -> FleetIntent {
    FleetIntent {
        keel_defenses: false,
        cargo_fill: None,
        attack_group: None,
        mission: Mission::Hold,
        hold_hours: Some(hours),
        cargo: Resources::default(),
        ..super::intent(s, p, b, t)
    }
}
fn arrive(
    s: &mut GameState,
    r: &Ruleset,
    p: PlayerId,
    b: BodyId,
    e: &NewEvent,
    n: u128,
) -> ChangeSet {
    let result = run(s, r, p, b, e.at, n, Input::Event(e.event.clone()));
    apply(s, result)
}
fn supply(
    s: &mut GameState,
    r: &Ruleset,
    t: BodyId,
    fleet: FleetId,
    at: i64,
    fuel: i64,
    n: u128,
) -> ChangeSet {
    let host = s.bodies[&t].owner;
    let intent = DepotSupplyIntent {
        source_planet: t,
        fleet,
        deuterium: fuel * SCALE,
    };
    let q = quote_depot_supply(s, host, &intent, at, r).unwrap();
    let result = run(
        s,
        r,
        host,
        t,
        at,
        n,
        Input::Command(Command::World {
            action: WorldAction::SupplyHoldingFleet {
                intent,
                expected_terms_hash: q.terms_hash,
            },
        }),
    );
    apply(s, result)
}
#[test]
fn launch_rates_round_once_preserve_drive_terms_and_reject_irrelevant_hours() {
    let (mut s, r, p, b, t) = ready();
    let mut intent = hold(&s, p, b, t, 1);
    intent.ships = vec![ManifestStack {
        owner: p,
        ship_type: ShipType::EspionageProbe,
        count: 3,
    }];
    assert_eq!(
        holding_terms(&intent, &s.research[&p], &r)
            .unwrap()
            .unwrap()
            .fuel,
        SCALE
    );
    intent.ships = vec![ManifestStack {
        owner: p,
        ship_type: ShipType::HeavyFighter,
        count: 2,
    }];
    assert_eq!(
        holding_terms(&intent, &s.research[&p], &r)
            .unwrap()
            .unwrap()
            .fuel,
        15 * SCALE
    );
    intent.ships[0].ship_type = ShipType::SmallCargo;
    intent.ships[0].count = 1;
    intent.hold_hours = Some(4);
    let before = holding_terms(&intent, &s.research[&p], &r)
        .unwrap()
        .unwrap();
    assert_eq!(before.fuel, 4 * SCALE);
    s.research
        .get_mut(&p)
        .unwrap()
        .levels
        .insert(ResearchId::ImpulseDrive, 5);
    assert_eq!(
        holding_terms(&intent, &s.research[&p], &r)
            .unwrap()
            .unwrap()
            .fuel,
        8 * SCALE
    );
    assert_eq!(before.rates[&ShipType::SmallCargo], 10);
    intent.hold_hours = Some(3);
    assert_eq!(
        holding_terms(&intent, &s.research[&p], &r),
        Err(GameError::InvalidInput)
    );
    intent.hold_hours = Some(1);
    intent.mission = Mission::Transport;
    assert_eq!(
        holding_terms(&intent, &s.research[&p], &r),
        Err(GameError::InvalidInput)
    );
}
#[test]
fn holding_keeps_ownership_cargo_slot_and_original_return_then_stales_departure() {
    let (mut s, r, p, b, t) = ready();
    let mut intent = hold(&s, p, b, t, 2);
    intent.cargo.metal = 100 * SCALE;
    let q = quote_fleet(&s, p, &intent, 1000, &r).unwrap();
    let event = launch_raid(&mut s, &r, p, b, intent.clone(), 1000, 100);
    let arrival = arrive(&mut s, &r, p, b, &event, 101);
    let f = s
        .world
        .as_ref()
        .unwrap()
        .records
        .fleets
        .values()
        .next()
        .unwrap()
        .clone();
    assert_eq!(f.leg, MissionLeg::Holding);
    assert_eq!(f.due_at, event.at + 2 * HOLD_HOUR_MS);
    assert_eq!(f.cargo, intent.cargo);
    assert!(quote_fleet(&s, p, &intent, event.at, &r).is_err());
    validate_completed_assets(&s).unwrap();
    let result = run(
        &mut s,
        &r,
        p,
        b,
        event.at + 5,
        102,
        Input::Command(Command::World {
            action: WorldAction::RecallMission { fleet: f.id },
        }),
    );
    let recall = apply(&mut s, result);
    assert_eq!(recall.events[0].at, event.at + 5 + q.duration_ms);
    let saved = s.clone();
    arrive(&mut s, &r, p, b, &arrival.events[0], 103);
    assert_eq!(
        s.world.as_ref().unwrap().records.fleets,
        saved.world.as_ref().unwrap().records.fleets
    );
    arrive(&mut s, &r, p, b, &recall.events[0], 104);
    assert_eq!(
        s.world.as_ref().unwrap().records.fleets[&f.id].leg,
        MissionLeg::Returned
    );
    validate_completed_assets(&s).unwrap();
}
#[test]
fn zero_hour_hold_never_defends_and_relationship_revocation_preserves_paid_hold() {
    for hours in [0, 1] {
        let (mut s, r, p, b, t) = ready();
        let intent = hold(&s, p, b, t, hours);
        let event = launch_raid(&mut s, &r, p, b, intent, 1000, 110);
        s.world
            .as_mut()
            .unwrap()
            .holding_relationships
            .as_mut()
            .unwrap()
            .friends
            .clear();
        let arrival = arrive(&mut s, &r, p, b, &event, 111);
        assert_eq!(arrival.events.len(), 1);
        let f = s
            .world
            .as_ref()
            .unwrap()
            .records
            .fleets
            .values()
            .next()
            .unwrap();
        assert_eq!(
            f.leg,
            if hours == 0 {
                MissionLeg::Returning
            } else {
                MissionLeg::Holding
            }
        );
        let request = DepotSupplyIntent {
            source_planet: t,
            fleet: f.id,
            deuterium: SCALE,
        };
        assert_eq!(
            quote_depot_supply(&s, s.bodies[&t].owner, &request, event.at, &r),
            Err(GameError::HoldingUnavailable)
        );
    }
}
#[test]
fn supply_budget_boundary_stale_quote_departure_and_no_refund() {
    let (mut s, r, p, b, t) = ready();
    let host = s.bodies[&t].owner;
    let intent = hold(&s, p, b, t, 1);
    let event = launch_raid(&mut s, &r, p, b, intent, 1000, 120);
    let arrival = arrive(&mut s, &r, p, b, &event, 121);
    let f = s
        .world
        .as_ref()
        .unwrap()
        .records
        .fleets
        .values()
        .next()
        .unwrap()
        .clone();
    let at = event.at;
    let request = DepotSupplyIntent {
        source_planet: t,
        fleet: f.id,
        deuterium: 4000 * SCALE,
    };
    let q = quote_depot_supply(&s, host, &request, at, &r).unwrap();
    let c = supply(&mut s, &r, t, f.id, at, 4000, 122);
    assert_eq!(c.events[0].at, q.departure_at);
    let stale = run(
        &mut s,
        &r,
        host,
        t,
        at,
        123,
        Input::Command(Command::World {
            action: WorldAction::SupplyHoldingFleet {
                intent: request,
                expected_terms_hash: q.terms_hash,
            },
        }),
    );
    assert!(matches!(
        stale,
        TransitionResult::Rejected(GameError::QuoteChanged)
    ));
    supply(&mut s, &r, t, f.id, at + 1, 6000, 124);
    let w = &s.world.as_ref().unwrap().records;
    assert_eq!(
        depot_budget(1, t, at + HOLD_HOUR_MS - 1, &w.depot_supplies)
            .unwrap()
            .0,
        0
    );
    assert_eq!(
        depot_budget(1, t, at + HOLD_HOUR_MS, &w.depot_supplies)
            .unwrap()
            .0,
        4000 * SCALE
    );
    assert_eq!(
        depot_budget(2, t, at + 2, &w.depot_supplies).unwrap().0,
        10000 * SCALE
    );
    assert_eq!(depot_budget(0, t, at + 2, &w.depot_supplies).unwrap().0, 0);
    let latest = w.fleets[&f.id].clone();
    let request = DepotSupplyIntent {
        source_planet: t,
        fleet: f.id,
        deuterium: SCALE,
    };
    assert_eq!(
        quote_depot_supply(&s, host, &request, latest.due_at, &r),
        Err(GameError::HoldingUnavailable)
    );
    arrive(&mut s, &r, p, b, &arrival.events[0], 125);
    assert_eq!(s.world.as_ref().unwrap().records.fleets[&f.id], latest);
    let result = run(
        &mut s,
        &r,
        p,
        b,
        at + 2,
        126,
        Input::Command(Command::World {
            action: WorldAction::RecallMission { fleet: f.id },
        }),
    );
    apply(&mut s, result);
    assert_eq!(
        depot_budget(
            1,
            t,
            at + 2,
            &s.world.as_ref().unwrap().records.depot_supplies
        )
        .unwrap()
        .0,
        0
    );
}
#[test]
fn depot_rounding_uses_survivors_and_deletion_blocks_new_supply() {
    let (mut s, r, p, b, t) = ready();
    missiles::edit(
        &mut s,
        &r,
        b,
        9950,
        serde_json::json!({"op":"set","ships":{"HeavyFighter":2}}),
    );
    let mut intent = hold(&s, p, b, t, 1);
    intent.ships = vec![ManifestStack {
        owner: p,
        ship_type: ShipType::HeavyFighter,
        count: 1,
    }];
    let event = launch_raid(&mut s, &r, p, b, intent, 1000, 130);
    arrive(&mut s, &r, p, b, &event, 131);
    let f = s
        .world
        .as_ref()
        .unwrap()
        .records
        .fleets
        .values()
        .next()
        .unwrap();
    let request = DepotSupplyIntent {
        source_planet: t,
        fleet: f.id,
        deuterium: SCALE,
    };
    let host = s.bodies[&t].owner;
    assert_eq!(
        quote_depot_supply(&s, host, &request, event.at, &r)
            .unwrap()
            .extension_ms,
        480000
    );
    s.world
        .as_mut()
        .unwrap()
        .records
        .policies
        .get_mut(&p)
        .unwrap()
        .lifecycle = PlayerLifecycle::DeletionPending;
    assert_eq!(
        quote_depot_supply(&s, host, &request, event.at, &r),
        Err(GameError::HoldingUnavailable)
    );
    for (player, lifecycle, vacation, expected) in [
        (
            p,
            PlayerLifecycle::Active,
            true,
            GameError::HoldingUnavailable,
        ),
        (
            host,
            PlayerLifecycle::DeletionPending,
            false,
            GameError::ActorDraining,
        ),
        (
            host,
            PlayerLifecycle::Active,
            true,
            GameError::ActorVacation,
        ),
    ] {
        for owner in [p, host] {
            let policy = s
                .world
                .as_mut()
                .unwrap()
                .records
                .policies
                .get_mut(&owner)
                .unwrap();
            policy.lifecycle = PlayerLifecycle::Active;
            policy.vacation = VacationState::default();
        }
        let policy = s
            .world
            .as_mut()
            .unwrap()
            .records
            .policies
            .get_mut(&player)
            .unwrap();
        policy.lifecycle = lifecycle;
        policy.vacation = VacationState::Legacy(vacation);
        assert_eq!(
            quote_depot_supply(&s, host, &request, event.at, &r),
            Err(expected)
        );
    }
}
#[test]
fn capacity_counts_host_and_distinct_owners_at_arrival() {
    let (mut s, r, p, b, t) = ready();
    let intent = hold(&s, p, b, t, 1);
    let event = launch_raid(&mut s, &r, p, b, intent, 1000, 140);
    let template = s
        .world
        .as_ref()
        .unwrap()
        .records
        .fleets
        .values()
        .next()
        .unwrap()
        .clone();
    // Admission arithmetic alone: foreign fleets need not be in the visitor's economy to count.
    let mut records = s.world.as_ref().unwrap().records.clone();
    for n in 0..4 {
        let mut f = template.clone();
        f.id = FleetId(Uuid::from_u128(800 + n));
        f.owner = PlayerId(Uuid::from_u128(900 + n));
        f.leg = MissionLeg::Holding;
        f.authorization.actor = f.owner;
        for ship in &mut f.ships {
            ship.owner = f.owner;
        }
        for ship in &mut f.intent.ships {
            ship.owner = f.owner;
        }
        let mut terms = (*f.terms).clone();
        terms.intent = f.intent.clone();
        f.terms = terms.seal();
        records.fleets.insert(f.id, f);
    }
    s.world.as_mut().unwrap().records = records;
    let result = run(&mut s, &r, p, b, event.at, 141, Input::Event(event.event));
    apply(&mut s, result);
    assert_eq!(
        s.world.as_ref().unwrap().records.fleets[&template.id].leg,
        MissionLeg::Returning
    );
}

#[test]
fn same_player_on_both_sides_receives_defender_report_and_keeps_held_assets() {
    held_combat(false);
}
#[test]
fn lunar_stationed_and_holding_defenders_fight_together_with_separate_ownership() {
    held_combat(true);
}
fn held_combat(lunar: bool) {
    let (mut s, r, p, b, t) = ready();
    for (n, body) in [b, t].into_iter().enumerate() {
        missiles::edit(
            &mut s,
            &r,
            body,
            10000 + n as u128,
            serde_json::json!({"op":"set","ships":{"Battleship":10},"research":{"ComputerTechnology":4}}),
        );
    }
    let t = if lunar {
        let moon = moons::add_moon(&mut s, t, 29200);
        set_units(
            &mut s,
            &r,
            moon,
            ManufacturedItem::Ship(ShipType::Battleship),
            10,
        );
        moon
    } else {
        t
    };
    let hold = hold(&s, p, b, t, 1);
    let arrival = launch_raid(&mut s, &r, p, b, hold, 1000, 200);
    arrive(&mut s, &r, p, b, &arrival, 201);
    let held = s
        .world
        .as_ref()
        .unwrap()
        .records
        .fleets
        .values()
        .next()
        .unwrap()
        .clone();
    let mut attack = super::intent(&s, p, b, t);
    attack.mission = Mission::Attack;
    let battle = launch_raid(&mut s, &r, p, b, attack, arrival.at + 1, 202);
    arrive(&mut s, &r, p, b, &battle, 203);
    let records = &s.world.as_ref().unwrap().records;
    let report = records
        .reports
        .values()
        .find(|r| r.kind == "Combat")
        .unwrap();
    assert_eq!(report.payloads[&p]["kind"], "Combat");
    assert_eq!(
        report.payloads[&p]["participants"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    for payload in report.payloads.values() {
        for participant in payload["participants"].as_array().unwrap() {
            let location_body = if participant["side"] == "Defender" {
                t
            } else {
                b
            };
            assert_eq!(
                participant["location"],
                serde_json::json!({
                    "coordinates": s.bodies[&location_body].coordinates,
                    "name": s.bodies[&location_body].name,
                    "kind": s.bodies[&location_body].kind,
                })
            );
        }
    }
    assert_eq!(records.fleets[&held.id].leg, MissionLeg::Holding);
    assert_eq!(records.fleets[&held.id].due_at, held.due_at);
    validate_completed_assets(&s).unwrap();
}

#[test]
fn host_block_vetoes_alliance_but_sender_block_alone_does_not_and_missing_coverage_fails() {
    let (mut s, _, p, _, t) = ready();
    let host = s.bodies[&t].owner;
    let rel = s
        .world
        .as_mut()
        .unwrap()
        .holding_relationships
        .as_mut()
        .unwrap();
    rel.friends.clear();
    let alliance = Uuid::from_u128(10101);
    rel.alliances.extend([(p, alliance), (host, alliance)]);
    rel.blocks.insert((p, host));
    assert_eq!(can_hold(&s, p, host), Ok(()));
    s.world
        .as_mut()
        .unwrap()
        .holding_relationships
        .as_mut()
        .unwrap()
        .blocks
        .insert((host, p));
    assert_eq!(can_hold(&s, p, host), Err(GameError::HoldingUnavailable));
    s.world
        .as_mut()
        .unwrap()
        .holding_relationships
        .as_mut()
        .unwrap()
        .covered
        .remove(&host);
    assert_eq!(can_hold(&s, p, host), Err(GameError::PolicyUnavailable));
}

#[test]
fn holding_arithmetic_rejects_overflow_and_sub_millisecond_supply_without_debit() {
    let (mut s, r, p, b, t) = ready();
    let intent = hold(&s, p, b, t, 1);
    let event = launch_raid(&mut s, &r, p, b, intent, 1000, 240);
    arrive(&mut s, &r, p, b, &event, 241);
    let fleet = s
        .world
        .as_mut()
        .unwrap()
        .records
        .fleets
        .values_mut()
        .next()
        .unwrap();
    let mut terms = (*fleet.terms).clone();
    let holding = terms.holding.as_mut().unwrap();
    holding.rates.insert(ShipType::SmallCargo, i64::MAX);
    assert_eq!(
        holding_rate(
            &[ShipStack {
                owner: p,
                ship_type: ShipType::SmallCargo,
                count: i64::MAX
            }],
            holding
        ),
        Err(GameError::NumericRange)
    );
    holding.rates.insert(ShipType::SmallCargo, 1_000_000_000);
    fleet.terms = terms.seal();
    let request = DepotSupplyIntent {
        source_planet: t,
        fleet: fleet.id,
        deuterium: SCALE,
    };
    let before = s.clone();
    assert_eq!(
        quote_depot_supply(&s, s.bodies[&t].owner, &request, event.at, &r),
        Err(GameError::ExtensionTooSmall)
    );
    assert_eq!(s, before);
}

#[test]
fn lunar_hold_uses_its_parent_depot_budget_and_keeps_body_inventories_separate() {
    let (mut s, r, p, b, t) = ready();
    missiles::edit(
        &mut s,
        &r,
        b,
        28699,
        serde_json::json!({"op":"set","research":{"ComputerTechnology":4}}),
    );
    let mb = moons::add_moon(&mut s, b, 28700);
    let mt = moons::add_moon(&mut s, t, 28701);
    s.bodies.get_mut(&mb).unwrap().checkpoint.amounts = Resources::all(100_000 * SCALE);
    set_units(
        &mut s,
        &r,
        mb,
        ManufacturedItem::Ship(ShipType::SmallCargo),
        1,
    );
    let moon_request = hold(&s, p, mb, mt, 1);
    let planet_request = hold(&s, p, b, t, 1);
    let a = launch_raid(&mut s, &r, p, mb, moon_request, 1000, 28702);
    let a2 = launch_raid(&mut s, &r, p, b, planet_request, 1001, 28703);
    let host = s.bodies[&t].owner;
    s.world
        .as_mut()
        .unwrap()
        .homeworlds
        .extend([(p, b), (host, t)]);
    let parent_abandonment = quote_abandonment(&s, host, t, 1001, &r).unwrap();
    assert!(
        parent_abandonment
            .blockers
            .iter()
            .any(|b| b == "Allied fleets are inbound or holding here.")
    );
    let origin_abandonment = quote_abandonment(&s, p, b, 1001, &r).unwrap();
    assert!(
        origin_abandonment
            .blockers
            .iter()
            .any(|b| b.contains("active fleet depends"))
    );
    arrive(&mut s, &r, p, mb, &a, 28704);
    arrive(&mut s, &r, p, b, &a2, 28705);
    let w = &s.world.as_ref().unwrap().records;
    let lunar = w.fleets.values().find(|f| held_at(f, mt)).unwrap().id;
    let planetary = w.fleets.values().find(|f| held_at(f, t)).unwrap().id;
    assert_ne!(lunar, planetary);
    assert!(!s.inventories.iter().any(|x| x.body == mt && x.count > 0));
    let moon_before = s.bodies[&mt].clone();
    let parent_before = settle_production(&s, &s.bodies[&t], a2.at, &r)
        .unwrap()
        .amounts;
    supply(&mut s, &r, t, lunar, a2.at, 4000, 28706);
    supply(&mut s, &r, t, planetary, a2.at, 6000, 28707);
    assert_eq!(s.bodies[&mt], moon_before);
    assert_eq!(
        s.bodies[&t].checkpoint.amounts.deuterium,
        parent_before.deuterium - 10_000 * SCALE
    );
    let host = s.bodies[&t].owner;
    let request = DepotSupplyIntent {
        source_planet: t,
        fleet: lunar,
        deuterium: SCALE,
    };
    assert_eq!(
        quote_depot_supply(&s, host, &request, a2.at, &r),
        Err(GameError::DepotBudgetExceeded)
    );
    assert_eq!(depot_source_for_body(&s, mt).unwrap(), t);
    s.coverage.bodies.remove(&t);
    assert_eq!(
        depot_source_for_body(&s, mt),
        Err(GameError::PolicyUnavailable)
    );
    s.coverage.bodies.insert(t);
    let result = run(
        &mut s,
        &r,
        p,
        mb,
        a2.at + 1,
        28708,
        Input::Command(Command::World {
            action: WorldAction::RecallMission { fleet: lunar },
        }),
    );
    let recalled = apply(&mut s, result);
    arrive(&mut s, &r, p, mb, &recalled.events[0], 28709);
    assert_eq!(
        s.inventories
            .iter()
            .filter(|x| x.body == mb && x.item == ManufacturedItem::Ship(ShipType::SmallCargo))
            .map(|x| x.count)
            .sum::<i64>(),
        1
    );
    assert!(held_at(
        &s.world.as_ref().unwrap().records.fleets[&planetary],
        t
    ));
    validate_completed_assets(&s).unwrap();
}

#[test]
fn mixed_dreadnought_hold_uses_slowest_ship_and_rounds_fractional_fuel_once() {
    let (mut s, r, p, b, t) = ready();
    fixture_research(&mut s, &r, p, ResearchId::HyperspaceDrive, 7);
    set_units(
        &mut s,
        &r,
        b,
        ManufacturedItem::Ship(ShipType::Dreadnought),
        3,
    );
    let mut intent = hold(&s, p, b, t, 2);
    intent.ships.push(ManifestStack {
        owner: p,
        ship_type: ShipType::Dreadnought,
        count: 3,
    });
    let quote = quote_fleet(&s, p, &intent, 0, &r).unwrap();
    let hold = quote.holding.as_ref().unwrap();
    assert_eq!(hold.fuel, 3 * SCALE); // One Small Cargo for two hours + 0.6 for the Dreadnoughts.
    let (duration, flight_fuel) = exact_flight_arithmetic(
        quote.distance,
        &[(5000, 10, 1), (310, 1, 3)],
        100,
        i64::from(r.speed),
    )
    .unwrap();
    assert_eq!(quote.duration_ms, duration);
    assert_eq!(
        quote.maximum_payload,
        3_005_000 * SCALE - flight_fuel - hold.fuel
    );
}
