use super::*;

fn add(s: &mut GameState, r: &Ruleset, p: PlayerId, q: QuoteRequest, n: u128) -> ChangeSet {
    let expected_terms_hash = quote(s, Actor::Player(p), &q, 0, r).unwrap().terms_hash;
    let command = match q {
        QuoteRequest::Upgrade { body, building } => Command::StartUpgrade {
            body,
            building,
            expected_terms_hash,
        },
        QuoteRequest::Demolition { body, building } => Command::StartDemolition {
            body,
            building,
            expected_terms_hash,
        },
        QuoteRequest::Research { host, research } => Command::StartResearch {
            host,
            research,
            expected_terms_hash,
        },
        _ => unreachable!(),
    };
    run(s, r, Actor::Player(p), 0, n, Input::Command(command))
}

fn due(s: &mut GameState, r: &Ruleset, job: &ChangeSet, n: u128) -> ChangeSet {
    let e = &job.events[0];
    run(
        s,
        r,
        Actor::Scheduler,
        e.at,
        n,
        Input::Event(e.event.clone()),
    )
}

fn mine(body: BodyId) -> QuoteRequest {
    QuoteRequest::Upgrade {
        body,
        building: Building::MetalMine,
    }
}

#[test]
fn each_body_can_plan_two_more_levels_and_starts_each_at_the_predecessor_deadline() {
    let (mut s, r, p, b) = prepared();
    let other = research_network::colony(&mut s, b, 900, 1);
    let first = add(&mut s, &r, p, mine(b), 16001);
    let after_payment = s.bodies[&b].checkpoint.clone();
    for n in [16002, 16003] {
        let change = add(&mut s, &r, p, mine(b), n);
        assert!(change.events.is_empty() && change.bodies.is_empty());
    }
    assert_eq!(s.bodies[&b].checkpoint, after_payment);
    let active = &s.constructions[&first.constructions[0].id];
    assert_eq!(
        active
            .waiting
            .iter()
            .map(|x| x.target_level)
            .collect::<Vec<_>>(),
        [2, 3]
    );
    assert_eq!(
        quote(&s, Actor::Player(p), &mine(b), 0, &r),
        Err(GameError::QueueCapacity)
    );
    add(&mut s, &r, p, mine(other), 16004);
    let before = settle_production(&s, &s.bodies[&b], first.events[0].at, &r)
        .unwrap()
        .amounts;
    let second = due(&mut s, &r, &first, 16005);
    assert_eq!(
        second.constructions[0].status,
        ConstructionStatus::Completed
    );
    assert!(second.constructions[0].waiting.is_empty());
    let active = &second.constructions[1];
    assert_eq!(
        (active.target_level, active.started_at, active.waiting.len()),
        (2, first.events[0].at, 1)
    );
    assert_eq!(active.paid.metal, 90 * SCALE);
    assert_eq!(
        s.bodies[&b].checkpoint.amounts.metal,
        before.metal - 90 * SCALE
    );
    let third = due(&mut s, &r, &second, 16006);
    assert_eq!(third.constructions[1].target_level, 3);
    assert!(due(&mut s, &r, &third, 16007).events.is_empty());
    assert_eq!(s.bodies[&b].levels[&Building::MetalMine], 3);
    assert_eq!(s.bodies[&other].levels[&Building::MetalMine], 0);
}

#[test]
fn unpaid_shortfall_clears_tail_only_when_the_first_level_finishes() {
    let (mut s, r, p, b) = prepared();
    let other = research_network::colony(&mut s, b, 901, 1);
    let first = add(&mut s, &r, p, mine(b), 16011);
    let other_job = add(&mut s, &r, p, mine(other), 16012);
    add(&mut s, &r, p, mine(other), 16013);
    s.bodies.get_mut(&b).unwrap().checkpoint.amounts = Resources::all(0);
    add(&mut s, &r, p, mine(b), 16014);
    add(&mut s, &r, p, mine(b), 16015);
    let result = due(&mut s, &r, &first, 16016);
    assert!(result.events.is_empty());
    assert_eq!(result.constructions.len(), 1);
    assert_eq!(
        result.constructions[0].status,
        ConstructionStatus::Completed
    );
    assert!(result.constructions[0].waiting.is_empty());
    assert_eq!(
        s.constructions[&other_job.constructions[0].id]
            .waiting
            .len(),
        1
    );
    assert_eq!(s.bodies[&b].levels[&Building::MetalMine], 1);
}

#[test]
fn research_uses_one_lane_across_hosts_and_pays_only_the_selected_host_at_start() {
    let (mut s, r, p, b) = prepared();
    let other = research_network::colony(&mut s, b, 902, 6);
    let technology = |host| QuoteRequest::Research {
        host,
        research: ResearchId::ComputerTechnology,
    };
    let first = add(&mut s, &r, p, technology(b), 16021);
    let host_funds = s.bodies[&other].checkpoint.clone();
    add(&mut s, &r, p, technology(other), 16022);
    add(&mut s, &r, p, technology(b), 16023);
    assert_eq!(s.bodies[&other].checkpoint, host_funds);
    assert_eq!(
        quote(&s, Actor::Player(p), &technology(other), 0, &r),
        Err(GameError::QueueCapacity)
    );
    let source = s.bodies[&b].checkpoint.clone();
    let before = settle_production(&s, &s.bodies[&other], first.events[0].at, &r)
        .unwrap()
        .amounts;
    let second = due(&mut s, &r, &first, 16024);
    let op = &second.research_operations[1];
    assert_eq!(
        (op.host, op.target_level, op.waiting[0].host),
        (other, 2, b)
    );
    assert_eq!(op.commitment.started_at, first.events[0].at);
    assert_eq!(s.bodies[&b].checkpoint, source);
    assert_eq!(
        s.bodies[&other].checkpoint.amounts.crystal,
        before.crystal - op.commitment.paid.crystal
    );
}

#[test]
fn depth_changes_grandfather_the_plan_and_a_trim_requires_its_current_revision() {
    let (mut s, r, p, b) = prepared();
    let job = add(&mut s, &r, p, mine(b), 16031);
    add(&mut s, &r, p, mine(b), 16032);
    add(&mut s, &r, p, mine(b), 16033);
    let mut artifact = r.artifact.clone();
    artifact
        .progression
        .as_mut()
        .unwrap()
        .development_queue_depth = 1;
    let r = Ruleset::from_artifact(artifact, r.speed).unwrap();
    s.profile_hash = r.hash.clone();
    assert_eq!(
        quote(&s, Actor::Player(p), &mine(b), 0, &r),
        Err(GameError::QueueCapacity)
    );
    let id = job.constructions[0].id;
    let trim = |expected_revision| {
        Input::Command(Command::TrimDevelopmentQueue {
            operation: id,
            expected_revision,
            keep_waiting: 1,
        })
    };
    let mut stale = common::input(&s, &r, Actor::Player(p), 0, 16034, trim(1));
    stale.protocol = 3;
    stale.schema_version = 3;
    assert_eq!(
        transition(&s, &stale, &r),
        TransitionResult::Rejected(GameError::QuoteChanged)
    );
    let trimmed = run(&mut s, &r, Actor::Player(p), 0, 16035, trim(2));
    assert!(trimmed.bodies.is_empty() && trimmed.cancelled_events.is_empty());
    let next = due(&mut s, &r, &job, 16036);
    assert_eq!(next.constructions[1].target_level, 2);
    assert!(next.constructions[1].waiting.is_empty());
}

#[test]
fn queue_can_plan_a_building_unlocked_by_the_active_upgrade() {
    let (mut s, r, p, b) = fixture();
    s.bodies
        .get_mut(&b)
        .unwrap()
        .levels
        .insert(Building::RoboticsFactory, 1);
    s.bodies.get_mut(&b).unwrap().checkpoint.amounts = Resources::all(50_000 * SCALE);
    let yard = QuoteRequest::Upgrade {
        body: b,
        building: Building::Shipyard,
    };
    assert!(
        inspect_development_order(&s, Actor::Player(p), &yard, 0, &r)
            .unwrap()
            .blockers
            .iter()
            .any(|b| b.code == GameError::PrerequisiteMissing)
    );
    let factory = add(
        &mut s,
        &r,
        p,
        QuoteRequest::Upgrade {
            body: b,
            building: Building::RoboticsFactory,
        },
        16041,
    );
    add(&mut s, &r, p, yard, 16042);
    let next = due(&mut s, &r, &factory, 16043);
    assert_eq!(next.constructions[1].building, Building::Shipyard);
}

#[test]
fn a_changed_price_clears_a_waiting_order_and_a_stale_quote_cannot_become_an_immediate_start() {
    let (mut s, r, p, b) = prepared();
    let job = add(&mut s, &r, p, mine(b), 16061);
    let stale = quote(&s, Actor::Player(p), &mine(b), 0, &r)
        .unwrap()
        .terms_hash;
    add(&mut s, &r, p, mine(b), 16062);
    let mut artifact = r.artifact.clone();
    artifact
        .buildings
        .get_mut(&Building::MetalMine)
        .unwrap()
        .base[0] *= 2;
    let r = Ruleset::from_artifact(artifact, r.speed).unwrap();
    s.profile_hash = r.hash.clone();
    let completed = due(&mut s, &r, &job, 16063);
    assert!(completed.events.is_empty());
    assert!(completed.constructions[0].waiting.is_empty());
    let mut replay = common::input(
        &s,
        &r,
        Actor::Player(p),
        job.events[0].at,
        16064,
        Input::Command(Command::StartUpgrade {
            body: b,
            building: Building::MetalMine,
            expected_terms_hash: stale,
        }),
    );
    replay.protocol = 3;
    replay.schema_version = 3;
    assert_eq!(
        transition(&s, &replay, &r),
        TransitionResult::Rejected(GameError::QuoteChanged)
    );
}

#[test]
fn cancellation_refunds_only_the_active_level_and_discards_its_unpaid_tail() {
    let (mut s, r, p, b) = prepared();
    let before = s.bodies[&b].checkpoint.amounts;
    let job = add(&mut s, &r, p, mine(b), 16071);
    add(&mut s, &r, p, mine(b), 16072);
    let cancelled = run(
        &mut s,
        &r,
        Actor::Player(p),
        0,
        16073,
        Input::Command(Command::CancelConstruction {
            operation: job.constructions[0].id,
        }),
    );
    assert_eq!(s.bodies[&b].checkpoint.amounts, before);
    assert!(cancelled.constructions[0].waiting.is_empty() && cancelled.events.is_empty());
    assert!(due(&mut s, &r, &job, 16074).events.is_empty());
    assert_eq!(s.bodies[&b].levels[&Building::MetalMine], 0);
}
