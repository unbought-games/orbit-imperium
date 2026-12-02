use super::*;

fn new_rules() -> Ruleset {
    standard_signup_rules(UniverseProfile::signup(1, 100).unwrap(), 1).unwrap()
}

#[test]
fn signup_enables_cargo_but_restarting_and_upgrading_a_saved_universe_preserve_its_policy() {
    let fresh = new_rules();
    assert_eq!(cargo_percent_per_level(&fresh), Some(5));
    let old: Ruleset =
        serde_json::from_str(include_str!("../fixtures/persistence/deathstar-rules.json")).unwrap();
    let upgraded = upgrade_standard_rules(&old).unwrap();
    for (rules, rate) in [(old, None), (upgraded, None), (fresh, Some(5))] {
        let json = serde_json::to_string(&rules).unwrap();
        let restarted: Ruleset = serde_json::from_str(&json).unwrap();
        restarted.validate().unwrap();
        assert_eq!(restarted.hash, rules.hash);
        assert_eq!(cargo_percent_per_level(&restarted), rate);
        assert_eq!(
            cargo_percent_per_level(&upgrade_standard_rules(&restarted).unwrap()),
            rate
        );
    }
}

fn world() -> (GameState, Ruleset, PlayerId, BodyId, BodyId) {
    let (mut s, r, p, b, t) = fixture_with_rules(new_rules());
    for body in s.bodies.values_mut() {
        body.levels = r.building_keys().into_iter().map(|key| (key, 0)).collect();
    }
    for research in s.research.values_mut() {
        research.levels = r.research_keys().into_iter().map(|key| (key, 0)).collect();
    }
    (s, r, p, b, t)
}

#[test]
fn stale_quote_is_rejected_and_accepted_harvest_survives_research_and_restart() {
    let (mut s, r, p, b, t) = world();
    let coordinates = s.bodies[&b].coordinates;
    let field = OperationId(Uuid::from_u128(900));
    s.world.as_mut().unwrap().records.debris.insert(
        field,
        DebrisField {
            id: field,
            coordinates,
            marker_present: true,
            metal: 100_000 * SCALE,
            crystal: 0,
            deuterium: 0,
            generation: 1,
            cleanup_at: next_debris_cleanup(0).unwrap(),
            revision: 0,
        },
    );
    let mut order = intent(&s, p, b, t);
    order.mission = Mission::Harvest;
    order.destination = MissionDestination::Debris {
        coordinates,
        field_identity: field,
    };
    order.ships.push(ManifestStack {
        owner: p,
        ship_type: ShipType::Recycler,
        count: 1,
    });
    fixture_research(&mut s, &r, p, ResearchId::HyperspaceDrive, 8);
    let old = quote_fleet(&s, p, &order, 0, &r).unwrap();
    assert_eq!(old.capacity, 25_000 * SCALE);
    fixture_research(&mut s, &r, p, ResearchId::HyperspaceTechnology, 8);
    let stale = run(
        &mut s,
        &r,
        p,
        b,
        0,
        900,
        Input::Command(Command::World {
            action: WorldAction::LaunchFleet {
                intent: order.clone(),
                expected_terms_hash: old.terms_hash.clone(),
            },
        }),
    );
    assert_eq!(stale, TransitionResult::Rejected(GameError::QuoteChanged));
    let q = quote_fleet(&s, p, &order, 0, &r).unwrap();
    assert_eq!(q.capacity, 35_000 * SCALE);
    assert_eq!((q.duration_ms, q.fuel), (old.duration_ms, old.fuel));
    assert_eq!(q.maximum_payload, q.capacity - q.fuel);
    let event = launch_raid(&mut s, &r, p, b, order, 0, 901);
    fixture_research(&mut s, &r, p, ResearchId::HyperspaceTechnology, 9);
    s = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
    let result = run(&mut s, &r, p, b, event.at, 902, Input::Event(event.event));
    apply(&mut s, result);
    let w = &s.world.as_ref().unwrap().records;
    assert_eq!(w.debris[&field].metal, 72_000 * SCALE);
    let report = &w
        .reports
        .values()
        .find(|r| r.kind == "Harvested")
        .unwrap()
        .payloads[&p];
    assert_eq!(report["harvested"]["metal"], (28_000 * SCALE).to_string());
    assert_eq!(
        w.fleets.values().next().unwrap().cargo.metal,
        28_010 * SCALE
    );
}

#[test]
fn probes_keep_only_their_fuel_tank_and_survivors_keep_each_hulls_launch_capacity() {
    let (mut s, r, p, b, t) = world();
    fixture_research(&mut s, &r, p, ResearchId::HyperspaceTechnology, 8);
    let mut order = intent(&s, p, b, t);
    order.cargo = Resources::default();
    order.ships[0].ship_type = ShipType::EspionageProbe;
    let quote = |order: &FleetIntent| quote_fleet(&s, p, order, 0, &r).unwrap();
    assert_eq!(quote(&order).capacity, 0);
    order.ships.push(ManifestStack {
        owner: p,
        ship_type: ShipType::SmallCargo,
        count: 2,
    });
    let mixed = quote(&order);
    assert_eq!(mixed.capacity, 14000 * SCALE);
    let survivors = [
        ShipStack {
            owner: p,
            ship_type: ShipType::SmallCargo,
            count: 1,
        },
        ShipStack {
            owner: p,
            ship_type: ShipType::EspionageProbe,
            count: 1,
        },
    ];
    assert_eq!(
        committed_capacity(&survivors, &mixed, &r).unwrap(),
        7000 * SCALE
    );
}
