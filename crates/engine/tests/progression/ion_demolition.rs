use super::*;

fn set_ion(s: &mut GameState, p: PlayerId, level: u32) {
    s.research
        .get_mut(&p)
        .unwrap()
        .levels
        .insert(ResearchId::IonTechnology, level);
}

#[test]
fn demolition_quotes_payments_and_refunds_follow_the_saved_formula() {
    let (mut original, classic, p, b) = ion_fixture();
    original
        .bodies
        .get_mut(&b)
        .unwrap()
        .levels
        .insert(Building::MetalMine, 4);
    let fresh =
        standard_signup_rules(UniverseProfile::signup(1, 5).unwrap(), classic.speed).unwrap();
    let mut artifact = classic.artifact.clone();
    artifact.progression.as_mut().unwrap().demolition_formula = fresh
        .artifact
        .progression
        .as_ref()
        .unwrap()
        .demolition_formula
        .clone();
    let discounted = Ruleset::from_artifact(artifact, classic.speed).unwrap();
    let demolition = QuoteRequest::Demolition {
        body: b,
        building: Building::MetalMine,
    };
    let upgrade = QuoteRequest::Upgrade {
        body: b,
        building: Building::MetalMine,
    };
    // Normal crystal is floor(33.75) = 33. At Ion 1 the player owes floor(33 * .96) = 31.
    for (r, level, cost) in [
        (&classic, 25, [135, 33, 0]),
        (&discounted, 0, [135, 33, 0]),
        (&discounted, 1, [129, 31, 0]),
        (&discounted, 24, [5, 1, 0]),
        (&discounted, 25, [0, 0, 0]),
        (&discounted, u32::MAX, [0, 0, 0]),
    ] {
        let mut s = original.clone();
        s.profile_hash = r.hash.clone();
        set_ion(&mut s, p, level);
        let quote = inspect_progression(&s, Actor::Player(p), &demolition, 0, r).unwrap();
        let terms = quote.terms.unwrap();
        let payment = Resources::from_values(cost.map(|n| n * SCALE));
        assert_eq!(terms.paid(), payment);
        assert_eq!(terms.duration(), 8_000);
        assert_eq!(
            inspect_progression(&s, Actor::Player(p), &upgrade, 0, r)
                .unwrap()
                .terms
                .unwrap()
                .paid(),
            Resources::from_values([303, 75, 0].map(|n| n * SCALE)),
        );
        let cmd = command(&s, r, p, 0, demolition.clone());
        let before = s.bodies[&b].checkpoint.amounts;
        let start = run(&mut s, r, Actor::Player(p), 0, 60_000, Input::Command(cmd));
        let job = &start.constructions[0];
        assert_eq!(job.paid, payment);
        assert_eq!(job.due_at, 8_000);
        for ((a, z), debit) in before
            .values()
            .into_iter()
            .zip(s.bodies[&b].checkpoint.amounts.values())
            .zip(payment.values())
        {
            assert_eq!(a - z, debit);
        }
        assert_eq!(reserved_fields(&s, b).unwrap(), 0);
        assert_eq!(s.bodies[&b].levels[&Building::MetalMine], 4);
        blocked(
            &s,
            r,
            p,
            0,
            demolition.clone(),
            GameError::ActiveConstruction,
        );

        // Restore an outstanding job, then change research before either possible outcome.
        let mut restored: GameState =
            serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        set_ion(&mut restored, p, if level == 0 { 25 } else { 0 });
        let mut cancelled = restored.clone();
        run(
            &mut cancelled,
            r,
            Actor::Player(p),
            1,
            60_001,
            Input::Command(Command::CancelConstruction { operation: job.id }),
        );
        assert_eq!(cancelled.bodies[&b].checkpoint.amounts, before);
        assert_eq!(cancelled.bodies[&b].levels[&Building::MetalMine], 4);
        run(
            &mut restored,
            r,
            Actor::Scheduler,
            job.due_at,
            60_002,
            Input::Event(start.events[0].event.clone()),
        );
        assert_eq!(restored.bodies[&b].levels[&Building::MetalMine], 3);
    }
}
