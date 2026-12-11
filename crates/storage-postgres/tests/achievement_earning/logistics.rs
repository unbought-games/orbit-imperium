use orbit_storage_postgres::PgStore;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Route {
    pool: PgPool,
    universe: Uuid,
    epoch: Uuid,
    alliance: Uuid,
}

impl Route {
    async fn open() -> Self {
        let url = std::env::var("TEST_DATABASE_URL").unwrap();
        PgStore::connect(&url)
            .await
            .unwrap()
            .migrate()
            .await
            .unwrap();
        let pool = PgPool::connect(&url).await.unwrap();
        let universe = Uuid::new_v4();
        let epoch = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO achievement_seasons(universe,epoch,earn_enabled) VALUES($1,$2,true)",
        )
        .bind(universe)
        .bind(epoch)
        .execute(&pool)
        .await
        .unwrap();
        Self {
            pool,
            universe,
            epoch,
            alliance: Uuid::new_v4(),
        }
    }

    async fn receipt(
        &self,
        sender: Uuid,
        recipient: Uuid,
        target: Uuid,
        at: i64,
        sequence: i64,
    ) -> (Uuid, Uuid) {
        let input = Uuid::new_v4();
        let fleet = Uuid::new_v4();
        let facts = json!({"recipient":recipient,"target":target,"origin":sender,"origin_kind":"Planet","system":[1,20],
            "transport":true,"alliance":self.alliance});
        sqlx::query("INSERT INTO achievement_observations(universe,epoch,input,kind,player,object,at_ms,phase,sequence,facts)
            VALUES($1,$2,$3,'cargo-arrival',$4,$5,$6,0,$7,$8)").bind(self.universe).bind(self.epoch)
            .bind(input).bind(sender).bind(fleet).bind(at).bind(sequence).bind(facts).execute(&self.pool).await.unwrap();
        (input, fleet)
    }

    async fn rules(
        &self,
        sender: Uuid,
        (input, fleet): (Uuid, Uuid),
    ) -> Vec<(Uuid, String, Value)> {
        sqlx::query_as(include_str!(
            "../../src/achievements/logistics/delivery_rules.sql"
        ))
        .bind(self.universe)
        .bind(self.epoch)
        .bind(sender)
        .bind(fleet)
        .bind(input)
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }
}

#[tokio::test]
async fn cargo_sequences_require_distinct_dates_and_ordered_reciprocal_receipts() {
    let route = Route::open().await;
    let a = Uuid::new_v4();
    let b = Uuid::new_v4();
    let target = Uuid::new_v4();
    let day = 86_400_000;
    for n in [0, 0, 1, 2, 3] {
        route.receipt(a, b, target, n * day, 0).await;
    }
    let fifth_date = route.receipt(a, b, target, day * 4, 4).await;
    let later_reply = route.receipt(b, a, Uuid::new_v4(), day * 4, 5).await;
    let first = route.rules(a, fifth_date).await;
    assert!(
        first
            .iter()
            .any(|(p, id, _)| *p == a && id == "regular-route")
    );
    assert!(
        !first
            .iter()
            .any(|(_, id, _)| id == "revolving-door" || id == "dinner-for-two")
    );

    let second = route.rules(b, later_reply).await;
    assert!(
        second
            .iter()
            .any(|(p, id, _)| *p == b && id == "revolving-door")
    );
    for partner in [a, b] {
        assert!(
            second
                .iter()
                .any(|(p, id, _)| *p == partner && id == "dinner-for-two")
        );
    }
    // Two reciprocal receipts do not prove the first transport was still flying.
    assert!(!second.iter().any(|(_, id, _)| id == "round-trip"));
}

#[tokio::test]
async fn three_shipments_share_an_exact_body_and_a_sixty_second_window() {
    let route = Route::open().await;
    let owner = Uuid::new_v4();
    let other = Uuid::new_v4();
    let target = Uuid::new_v4();
    route.receipt(owner, other, target, 1, 0).await;
    route.receipt(owner, other, target, 20_000, 0).await;
    route.receipt(owner, other, Uuid::new_v4(), 30_000, 0).await;
    let just_in_time = route.receipt(owner, other, target, 60_001, 0).await;
    assert!(
        route
            .rules(owner, just_in_time)
            .await
            .iter()
            .any(|(_, id, _)| id == "by-appointment")
    );
    let too_late = route.receipt(owner, other, target, 80_001, 0).await;
    assert!(
        !route
            .rules(owner, too_late)
            .await
            .iter()
            .any(|(_, id, _)| id == "by-appointment")
    );
}

#[tokio::test]
async fn a_transport_earns_on_arrival_once_even_if_the_worker_replays_its_commit() {
    use orbit_application::*;
    use orbit_engine::{Resources, SCALE, ShipStack, ShipType};
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url).await.unwrap();
    store.migrate().await.unwrap();
    let pool = PgPool::connect(&url).await.unwrap();
    let universe = UniverseId(Uuid::new_v4());
    let start = 1_000_000;
    let passwords = std::array::from_fn(|_| Uuid::new_v4().to_string());
    store.seed(universe, start, 1, &passwords).await.unwrap();
    store.set_test_time(start).await.unwrap();
    let people: Vec<(Uuid,Uuid,Uuid)> = sqlx::query_as("SELECT p.id,b.id,u.epoch FROM players p JOIN bodies b ON b.owner=p.id JOIN universes u ON u.id=p.universe WHERE u.id=$1 ORDER BY p.id")
        .bind(universe.0).fetch_all(&pool).await.unwrap();
    let [(owner, origin, epoch), (_, target, _)] = people[..] else {
        panic!("expected two seeded homeworlds")
    };
    let actor = Actor::Player(PlayerId(owner));
    let epoch = Epoch(epoch);
    store
        .enable_achievement_earning(universe, epoch)
        .await
        .unwrap();

    let service = GameService::new(store.clone());
    let fleet = vec![ShipStack {
        owner: PlayerId(owner),
        ship_type: ShipType::SmallCargo,
        count: 1,
    }];
    let cargo = Resources::from_values([SCALE, 0, 0]);
    let quote = service
        .quote(
            actor,
            universe,
            QuoteRequest::Transport {
                origin: BodyId(origin),
                target: BodyId(target),
                ships: fleet.clone(),
                cargo,
                speed_percent: 100,
            },
        )
        .await
        .unwrap();
    service
        .submit(
            actor,
            universe,
            CommandEnvelope {
                command_id: command_id_at(start).into(),
                epoch,
                protocol: 2,
                command: Command::LaunchTransport {
                    origin: BodyId(origin),
                    target: BodyId(target),
                    ships: fleet,
                    cargo,
                    speed_percent: 100,
                    expected_terms_hash: quote.terms_hash,
                },
            },
        )
        .await
        .unwrap();
    let worker = WorkerId(Uuid::new_v4());
    service.step(universe, worker).await.unwrap();
    let earnings = || {
        sqlx::query_as::<_,(String,Uuid)>("SELECT achievement_id,earning_id FROM achievement_earnings WHERE player=$1 AND achievement_id IN ('first-delivery','one-item-no-bag','mixed-freight') ORDER BY achievement_id")
        .bind(owner).fetch_all(&pool)
    };
    assert!(earnings().await.unwrap().is_empty());
    let arrival = service.view(actor, universe).await.unwrap().fleets[0].due_at;
    store.set_test_time(arrival).await.unwrap();
    let claim = store.claim_next(universe, worker).await.unwrap().unwrap();
    let snapshot = store.load_claim(&claim).await.unwrap();
    let result = orbit_engine::transition(&snapshot.state, &claim.input, &snapshot.rules);
    assert!(matches!(
        store.commit_claim(&claim, result.clone()).await.unwrap(),
        CommitOutcome::Committed { .. }
    ));
    let earned = earnings().await.unwrap();
    assert_eq!(
        earned.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(),
        ["first-delivery", "one-item-no-bag"]
    );
    assert!(matches!(
        store.commit_claim(&claim, result).await.unwrap(),
        CommitOutcome::Committed { .. }
    ));
    assert_eq!(earnings().await.unwrap(), earned);
}

#[tokio::test]
async fn mobile_base_needs_contact_from_the_same_colony_within_72_hours_of_founding() {
    let route = Route::open().await;
    let owner = Uuid::new_v4();
    let colony = Uuid::new_v4();
    let target = Uuid::new_v4();
    let fleet = Uuid::new_v4();
    let launch = Uuid::new_v4();
    let battle = Uuid::new_v4();
    let founded = 1_790_000_000_000i64;
    let deadline = founded + 72 * 3_600_000;
    let record = |input: Uuid, kind: &'static str, at: i64, facts: Value| {
        sqlx::query("INSERT INTO achievement_observations(universe,epoch,input,kind,player,object,at_ms,phase,sequence,facts)
            VALUES($1,$2,$3,$4,$5,$6,$7,0,0,$8) ON CONFLICT(universe,epoch,input,kind,player,object) DO UPDATE SET facts=EXCLUDED.facts")
            .bind(route.universe).bind(route.epoch).bind(input).bind(kind).bind(owner).bind(fleet).bind(at).bind(facts).execute(&route.pool)
    };
    let qualifies = |body: Uuid, abandon_at: i64| {
        sqlx::query_as::<_, (Uuid, Uuid)>(include_str!(
            "../../src/achievements/logistics/mobile_attack_base.sql"
        ))
        .bind(route.universe)
        .bind(route.epoch)
        .bind(owner)
        .bind(body.to_string())
        .bind(founded)
        .bind(abandon_at)
        .fetch_optional(&route.pool)
    };
    let launch_facts =
        |sizable| json!({"origin":colony,"target":target,"at_least_100_military":sizable});
    let contact = |system, departure| {
        json!({"launch":departure,"origin":colony,"target":target,
        "origin_coordinates":{"galaxy":1,"system":50,"position":1},"coordinates":{"galaxy":1,"system":system,"position":7}})
    };
    record(launch, "raid-launch", founded + 1000, launch_facts(true))
        .await
        .unwrap();
    assert!(
        qualifies(colony, deadline).await.unwrap().is_none(),
        "a raid that was recalled cannot prove contact"
    );
    record(
        battle,
        "raid-contact",
        founded + 2000,
        contact(50, Uuid::new_v4()),
    )
    .await
    .unwrap();
    assert!(
        qualifies(colony, deadline).await.unwrap().is_none(),
        "contact must prove that exact launch"
    );
    record(battle, "raid-contact", founded + 2000, contact(51, launch))
        .await
        .unwrap();
    assert!(
        qualifies(colony, deadline).await.unwrap().is_none(),
        "the target was in a different system"
    );
    record(battle, "raid-contact", founded + 2000, contact(50, launch))
        .await
        .unwrap();
    record(launch, "raid-launch", founded + 1000, launch_facts(false))
        .await
        .unwrap();
    assert!(
        qualifies(colony, deadline).await.unwrap().is_none(),
        "the launch was below 100 military ships"
    );
    record(launch, "raid-launch", founded + 1000, launch_facts(true))
        .await
        .unwrap();
    assert!(
        qualifies(Uuid::new_v4(), deadline).await.unwrap().is_none(),
        "a different colony was abandoned"
    );
    assert!(qualifies(colony, deadline + 1).await.unwrap().is_none());
    assert_eq!(
        qualifies(colony, deadline).await.unwrap(),
        Some((battle, fleet))
    );
}
