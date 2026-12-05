use super::*;

pub(super) fn plasma_fixture() -> (GameState, Ruleset, PlayerId, BodyId) {
    let (mut s, old, p, b) = ion_fixture();
    let mut artifact = old.artifact.clone();
    let content: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../rules/content/plasma-technology.json"
    ))
    .unwrap();
    artifact.progression.as_mut().unwrap().research.insert(
        ResearchId::PlasmaTechnology,
        serde_json::from_value(content["research"].clone()).unwrap(),
    );
    let entry = artifact
        .catalog
        .iter_mut()
        .find(|e| e.key == CatalogKey::Research(ResearchId::PlasmaTechnology))
        .unwrap();
    entry.enabled = true;
    entry.requirements = serde_json::from_value(content["requirements"].clone()).unwrap();
    let r = Ruleset::from_artifact(artifact, old.speed).unwrap();
    s.profile_hash = r.hash.clone();
    for (key, level) in [
        (ResearchId::EnergyTechnology, 8),
        (ResearchId::LaserTechnology, 10),
        (ResearchId::IonTechnology, 5),
        (ResearchId::PlasmaTechnology, 0),
    ] {
        s.research.get_mut(&p).unwrap().levels.insert(key, level);
    }
    (s, r, p, b)
}

#[test]
fn plasma_requires_each_completed_gate_and_doubles_costs_with_exact_duration() {
    let (mut s, r, p, b) = plasma_fixture();
    let request = QuoteRequest::Research {
        host: b,
        research: ResearchId::PlasmaTechnology,
    };
    for (lab, energy, laser, ion) in [(3, 8, 10, 5), (4, 7, 10, 5), (4, 8, 9, 5), (4, 8, 10, 4)] {
        let mut missing = s.clone();
        missing
            .bodies
            .get_mut(&b)
            .unwrap()
            .levels
            .insert(Building::ResearchLab, lab);
        missing
            .research
            .get_mut(&p)
            .unwrap()
            .levels
            .insert(ResearchId::EnergyTechnology, energy);
        missing
            .research
            .get_mut(&p)
            .unwrap()
            .levels
            .insert(ResearchId::LaserTechnology, laser);
        missing
            .research
            .get_mut(&p)
            .unwrap()
            .levels
            .insert(ResearchId::IonTechnology, ion);
        blocked(
            &missing,
            &r,
            p,
            0,
            request.clone(),
            GameError::PrerequisiteMissing,
        );
        // A previously valid quote cannot bypass newly missing completed gates.
        let cmd = command(&s, &r, p, 0, request.clone());
        let mut input = common::input(&missing, &r, Actor::Player(p), 0, 9200, Input::Command(cmd));
        input.protocol = 3;
        input.schema_version = 3;
        let expected = if lab < 4 {
            GameError::QuoteChanged
        } else {
            GameError::PrerequisiteMissing
        };
        assert!(matches!(
            transition(&missing, &input, &r),
            TransitionResult::Rejected(code) if code == expected
        ));
    }
    let mut at = 0;
    for (level, costs, duration) in [
        (1, [2000, 4000, 1000], 432_000),
        (2, [4000, 8000, 2000], 864_000),
        (3, [8000, 16000, 4000], 1_728_000),
    ] {
        let terms = research_terms(
            &s.bodies[&b],
            &s.research[&p],
            ResearchId::PlasmaTechnology,
            &r,
        )
        .unwrap();
        assert_eq!(
            terms.paid(),
            Resources::from_values(costs.map(|n| n * SCALE))
        );
        assert_eq!(terms.duration(), duration);
        let cmd = command(&s, &r, p, at, request.clone());
        let started = run(
            &mut s,
            &r,
            Actor::Player(p),
            at,
            9300 + u128::from(level) * 2,
            Input::Command(cmd),
        );
        assert_eq!(
            s.research[&p].levels[&ResearchId::PlasmaTechnology],
            level - 1
        );
        blocked(&s, &r, p, at, request.clone(), GameError::ResearchActive);
        blocked(
            &s,
            &r,
            p,
            at,
            QuoteRequest::Upgrade {
                body: b,
                building: Building::ResearchLab,
            },
            GameError::LabLocked,
        );
        at = started.events[0].at;
        run(
            &mut s,
            &r,
            Actor::Scheduler,
            at,
            9301 + u128::from(level) * 2,
            Input::Event(started.events[0].event.clone()),
        );
        assert_eq!(s.research[&p].levels[&ResearchId::PlasmaTechnology], level);
    }
}

#[test]
fn plasma_paid_work_survives_disable_and_restart_with_exact_cancellation_refund() {
    for cancel in [true, false] {
        let (mut s, r, p, b) = plasma_fixture();
        let before = s.bodies[&b].checkpoint.amounts;
        let request = QuoteRequest::Research {
            host: b,
            research: ResearchId::PlasmaTechnology,
        };
        let cmd = command(&s, &r, p, 0, request.clone());
        let started = run(&mut s, &r, Actor::Player(p), 0, 9400, Input::Command(cmd));
        let op = started.research_operations[0].clone();
        assert_eq!(op.commitment.due_at, 432_000); // Legacy progression fixture runs at 10x.
        let mut artifact = r.artifact.clone();
        artifact
            .catalog
            .iter_mut()
            .find(|e| e.key == CatalogKey::Research(ResearchId::PlasmaTechnology))
            .unwrap()
            .enabled = false;
        artifact
            .progression
            .as_mut()
            .unwrap()
            .research
            .get_mut(&ResearchId::PlasmaTechnology)
            .unwrap()
            .base = [4000, 8000, 2000];
        let next = Ruleset::from_artifact(artifact, r.speed).unwrap();
        validate_rules_update(&r, &next).unwrap();
        s.profile_hash = next.hash.clone();
        s = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        if cancel {
            run(
                &mut s,
                &next,
                Actor::Player(p),
                op.commitment.due_at - 1,
                9401,
                Input::Command(Command::CancelResearch { operation: op.id }),
            );
            assert_eq!(s.bodies[&b].checkpoint.amounts, before);
        }
        run(
            &mut s,
            &next,
            Actor::Scheduler,
            op.commitment.due_at,
            9402,
            Input::Event(started.events[0].event.clone()),
        );
        assert_eq!(
            s.research[&p].levels[&ResearchId::PlasmaTechnology],
            u32::from(!cancel)
        );
        blocked(
            &s,
            &next,
            p,
            op.commitment.due_at,
            request,
            GameError::UnavailableContent,
        );
    }
}

#[test]
fn offline_colonies_split_production_at_plasma_completion_and_replay_is_idempotent() {
    let (mut s, legacy, p, host) = plasma_fixture();
    let mut artifact = legacy.artifact.clone();
    artifact.progression.as_mut().unwrap().plasma_mine_bonus_bps = Some([100, 66, 33]);
    let r = Ruleset::from_artifact(artifact, legacy.speed).unwrap();
    s.profile_hash = r.hash.clone();
    let b = s.bodies.get_mut(&host).unwrap();
    for building in [
        Building::MetalMine,
        Building::CrystalMine,
        Building::DeuteriumSynthesizer,
    ] {
        b.levels.insert(building, 1);
    }
    b.levels.insert(Building::SolarPlant, 4);
    b.checkpoint.amounts = Resources::from_values([5000 * SCALE, 6000 * SCALE, 3000 * SCALE]);
    let colony = research_network::colony(&mut s, host, 9531, 0);
    s.bodies.get_mut(&colony).unwrap().checkpoint.amounts = Resources::default();
    let cmd = command(
        &s,
        &r,
        p,
        0,
        QuoteRequest::Research {
            host,
            research: ResearchId::PlasmaTechnology,
        },
    );
    let started = run(&mut s, &r, Actor::Player(p), 0, 9532, Input::Command(cmd));
    let due = &started.events[0];
    assert_eq!(due.at, 432_000);
    // 10x universe at 40°C. All three level-one mines run at full power.
    let old_rates = Resources::from_values([630_000_000, 370_000_000, 140_800_000]);
    let new_rates = Resources::from_values([633_300_000, 371_452_000, 141_264_640]);
    assert_eq!(
        body_economy(&s, &s.bodies[&colony], &r).unwrap().gross,
        old_rates
    );
    assert_eq!(s.bodies[&colony].checkpoint.at, 0);
    // Restart with pending work, then deliver it and retry the same generation.
    s = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    let completed = run(
        &mut s,
        &r,
        Actor::Scheduler,
        due.at,
        9533,
        Input::Event(due.event.clone()),
    );
    assert_eq!(completed.bodies.len(), 2);
    let before = s.bodies.clone();
    let replay = run(
        &mut s,
        &r,
        Actor::Scheduler,
        due.at,
        9534,
        Input::Event(due.event.clone()),
    );
    assert!(replay.bodies.is_empty() && replay.research.is_empty());
    assert_eq!(s.bodies, before);
    for (id, opening) in [
        (colony, [0, 0, 0]),
        (host, [3000 * SCALE, 2000 * SCALE, 2000 * SCALE]),
    ] {
        let b = &s.bodies[&id];
        assert_eq!(b.checkpoint.at, due.at);
        let at_due = std::array::from_fn(|i| opening[i] + old_rates.values()[i] * 12 / 100);
        assert_eq!(b.checkpoint.amounts.values(), at_due);
        assert_eq!(body_economy(&s, b, &r).unwrap().gross, new_rates);
        let later = settle_production(&s, b, due.at + 3_600_000, &r).unwrap();
        assert_eq!(
            later.amounts.values(),
            std::array::from_fn(|i| at_due[i] + new_rates.values()[i])
        );
        let quote = inspect_progression(
            &s,
            Actor::Player(p),
            &QuoteRequest::Upgrade {
                body: id,
                building: Building::MetalMine,
            },
            due.at,
            &r,
        )
        .unwrap();
        let benefit = quote.building_benefit.unwrap();
        assert_eq!(
            (benefit.current.as_str(), benefit.target.as_str()),
            ("333300000", "733260000")
        );
    }
}

#[test]
fn plasma_mining_is_a_creation_default_and_retained_content_upgrades_preserve_rates() {
    let fresh = standard_signup_rules(UniverseProfile::signup(1, 100).unwrap(), 10).unwrap();
    let legacy =
        Ruleset::from_json(include_bytes!("../../../../rules/mvp-v1-slice-13.json")).unwrap();
    let (state, _, _, host) = common::fixture();
    let mut body = state.bodies[&host].clone();
    for b in Building::ALL {
        body.levels.insert(b, 1);
    }
    body.levels.insert(Building::SolarPlant, 4);
    let research = ProductionResearch {
        energy: 8,
        plasma: 7,
    };
    for (rules, rates) in [
        (legacy, [630_000_000, 370_000_000, 140_800_000]),
        (fresh, [653_100_000, 380_164_000, 144_052_480]),
    ] {
        let saved = serde_json::to_vec(&rules).unwrap();
        let restarted: Ruleset = serde_json::from_slice(&saved).unwrap();
        assert_eq!(serde_json::to_vec(&restarted).unwrap(), saved);
        assert_eq!(restarted.hash, rules.hash);
        let upgraded = upgrade_standard_rules(&restarted).unwrap();
        for version in [restarted, upgraded] {
            assert_eq!(
                plasma_mine_bonus_bps(&version),
                plasma_mine_bonus_bps(&rules)
            );
            let economy =
                production_economy(&body, &ProductionSettings::default(), 0, research, &version)
                    .unwrap();
            assert_eq!(economy.gross.values(), rates);
            if fusion_rule(&version).is_some() {
                let mut reactor = body.clone();
                reactor.levels.insert(Building::FusionReactor, 1);
                for storage in [
                    Building::MetalStorage,
                    Building::CrystalStorage,
                    Building::DeuteriumTank,
                ] {
                    reactor.levels.insert(storage, 0);
                }
                let fueled = production_economy(
                    &reactor,
                    &ProductionSettings::default(),
                    0,
                    research,
                    &version,
                )
                .unwrap();
                assert_eq!(fueled.gross.values(), rates);
                assert_eq!(fueled.energy.demand, economy.energy.demand);
                assert_eq!(fueled.fuel, 110 * SCALE);
                assert_eq!(fueled.net_deuterium, rates[2] - 110 * SCALE);
            }
        }
    }
}
