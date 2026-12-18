use super::*;
use orbit_storage_postgres::opening_bell::BellOrder;

struct Rehearsal {
    db: PgStore,
    controller: PgStore,
    scoped: bool,
    pool: PgPool,
    u: UniverseId,
    epoch: Epoch,
}
impl Rehearsal {
    async fn new(scoped: bool) -> Self {
        let url = std::env::var("TEST_DATABASE_URL").unwrap();
        let pool = PgPool::connect(&url).await.unwrap();
        sqlx::raw_sql("DROP SCHEMA public CASCADE; CREATE SCHEMA public")
            .execute(&pool)
            .await
            .unwrap();
        let db = PgStore::connect(&url).await.unwrap();
        db.migrate().await.unwrap();
        db.set_test_time(AT).await.unwrap();
        let u = UniverseId(Uuid::new_v4());
        let edits = json!({"version":1,"edits":[
            {"op":"add-player","user":"middle","password":"password","planet":"1:50:8"},
            {"op":"set","user":"middle","planet":"1:50:8","ships":{"SmallCargo":2,"EspionageProbe":8,"LightFighter":3,"Recycler":1},"resources":{"deuterium":100000},"research":{"CombustionDrive":5,"EspionageTechnology":10,"ComputerTechnology":8}},
            {"op":"add-player","user":"west","password":"password","planet":"1:1:8"},
            {"op":"alliance","user":"west","name":"Sons of the Last Sun","text":"SONS"},
            {"op":"add-player","user":"east","password":"password","planet":"1:100:8"},
            {"op":"set","user":"west","planet":"1:1:8","ships":{"SmallCargo":1},"resources":{"deuterium":10000},"research":{"CombustionDrive":4}},
            {"op":"set","user":"east","planet":"1:100:8","ships":{"SmallCargo":1},"resources":{"deuterium":10000},"research":{"CombustionDrive":4}}
        ]});
        db.apply_world_scenario(
            u,
            &serde_json::from_value(edits).unwrap(),
            ScenarioMode::Create,
            Uuid::new_v4(),
        )
        .await
        .unwrap();
        let epoch=Epoch(sqlx::query_scalar("UPDATE universes SET development=true,global_chat_enabled=true WHERE id=$1 RETURNING epoch").bind(u.0).fetch_one(&pool).await.unwrap());
        sqlx::query("UPDATE universe_policies_v2 SET max_players=3 WHERE universe=$1")
            .bind(u.0)
            .execute(&pool)
            .await
            .unwrap();
        db.opening_tern(u.0, epoch.0).await.unwrap();
        let new_signup = SessionService::new(db.clone())
            .signup(
                "another",
                "fixture-password",
                SignupPolicy {
                    universe: u,
                    max_players: 3,
                },
                None,
            )
            .await;
        assert!(matches!(new_signup, Err(ServiceError::UniverseFull)));
        db.opening_schedule(u.0, epoch.0, "signal", AT, Some(AT + 1000))
            .await
            .unwrap();
        db.opening_rehearse(u.0, epoch.0, AT).await.unwrap();
        if scoped {
            db.prepare_scoped_runtime(u, 100).await.unwrap();
            db.activate_scoped_runtime(u).await.unwrap();
        }
        let controller = PgStore::connect_with_limits(
            &url,
            orbit_storage_postgres::PoolLimits {
                admission: 0,
                reads: 0,
                worker: 4,
                control: 2,
                refresh: 0,
            },
        )
        .await
        .unwrap()
        .opening_controller()
        .unwrap();
        let f = Self {
            db,
            controller,
            scoped,
            pool,
            u,
            epoch,
        };
        f.advance().await;
        assert_eq!(f.status().await["installation"], Value::Null);
        f.db.opening_schedule(u.0, epoch.0, "vigil", AT + 2000, None)
            .await
            .unwrap();
        f.advance().await;
        assert_eq!(f.status().await["installation"], Value::Null);
        f.db.opening_rehearse(u.0, epoch.0, AT + 2000)
            .await
            .unwrap();
        f
    }
    async fn launch(&self, b: Binding, intent: FleetIntent) -> Uuid {
        let game = GameService::new(self.db.clone());
        let quote = game
            .world_query(
                principal(b),
                WorldQuery {
                    context: context(b),
                    query: WorldQueryKind::FleetQuote {
                        intent: intent.clone(),
                    },
                },
            )
            .await
            .unwrap();
        let pair = action(
            b,
            intent.origin,
            WorldAction::LaunchFleet {
                intent,
                expected_terms_hash: serde_json::from_value(quote.data["terms_hash"].clone())
                    .unwrap(),
            },
        );
        game.world_submit(principal(b), pair.clone()).await.unwrap();
        self.settle().await;
        let receipt = game
            .bound_receipt(principal(b), b, pair.gameplay.command_id)
            .await
            .unwrap();
        let ReceiptStatus::Committed { result_ids, .. } = receipt.status else {
            panic!("flight rejected: {receipt:?}")
        };
        result_ids[0].parse().unwrap()
    }
    async fn status(&self) -> Value {
        self.db
            .opening_bell_status(self.u, self.epoch)
            .await
            .unwrap()
    }
    async fn advance(&self) {
        self.controller.run_bell_work().await.unwrap();
    }
    async fn settle(&self) {
        // Poll the worker as an independent task, as serve does. The operator
        // and the game executor must not nest their large async frames.
        let game = GameService::new(self.db.clone());
        let (u, scoped) = (self.u, self.scoped);
        tokio::spawn(async move {
            loop {
                let worker = WorkerId(Uuid::new_v4());
                let step = if scoped {
                    game.step_scoped(u, worker, &InlineEngine).await
                } else {
                    game.step(u, worker).await
                };
                match step.unwrap() {
                    StepOutcome::Idle => return,
                    StepOutcome::Blocked { reason, .. } => panic!("blocked: {reason}"),
                    _ => {}
                }
            }
        })
        .await
        .unwrap();
    }
    async fn stage(&self) -> String {
        self.status().await["installation"]["stage"]
            .as_str()
            .unwrap()
            .into()
    }
    async fn scene_until(&self, stage: &str) {
        for _ in 0..12 {
            self.advance().await;
            self.settle().await;
            if self.stage().await == stage {
                return;
            }
        }
        panic!("expected {stage}, observed {}", self.status().await)
    }
    async fn body(&self, system: i32, position: i32) -> BodyId {
        BodyId(sqlx::query_scalar("SELECT id FROM bodies WHERE universe=$1 AND system=$2 AND position=$3 AND kind='Planet'").bind(self.u.0).bind(system).bind(position).fetch_one(&self.pool).await.unwrap())
    }
    async fn messages(&self) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT body FROM chat_messages WHERE universe=$1 AND room='global' ORDER BY sequence",
        )
        .bind(self.u.0)
        .fetch_all(&self.pool)
        .await
        .unwrap()
    }
}
fn id(v: &Value) -> Uuid {
    v.as_str().unwrap().parse().unwrap()
}
fn flight(
    b: Binding,
    home: BodyId,
    target: BodyId,
    owner: PlayerId,
    kind: BodyKind,
    mission: Mission,
    ship: ShipType,
) -> FleetIntent {
    FleetIntent {
        origin: home,
        destination: MissionDestination::Body {
            id: target,
            expected_kind: kind,
            expected_owner: owner,
        },
        mission,
        ships: vec![ManifestStack {
            owner: b.player,
            ship_type: ship,
            count: 1,
        }],
        cargo: Resources::default(),
        speed_percent: 100,
        hold_hours: None,
        attack_group: None,
        keel_defenses: false,
        cargo_fill: None,
    }
}
#[tokio::test]
async fn paid_observation_predicts_one_real_docking_and_exposes_two_distinct_targets() {
    let f = Rehearsal::new(true).await;
    f.db.set_global_chat_enabled(f.u, false).await.unwrap();
    let (a, b) = tokio::join!(
        f.db.advance_opening_bell(f.u, f.epoch),
        f.db.advance_opening_bell(f.u, f.epoch)
    );
    a.unwrap();
    b.unwrap();
    f.db.audit_universe(f.u).await.unwrap();
    let initial = f.status().await;
    let installation = &initial["installation"];
    let vigil = BodyId(id(&installation["vigil"]));
    let bell = BodyId(id(&installation["bell"]));
    let sons = PlayerId(id(&installation["recruiter"]));
    assert_ne!(vigil, bell);
    assert_eq!(
        installation["coordinates"],
        json!({"galaxy":1,"system":50,"position":7})
    );
    assert_eq!(initial["moon_parent"], json!(vigil));
    assert_eq!(initial["phalanx"], 10);
    let (name, tag): (String, String) =
        sqlx::query_as("SELECT name,tag FROM alliances WHERE id=$1 AND leader=$2")
            .bind(id(&installation["alliance"]))
            .bind(sons.0)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(name, "Sons of the Last Sun (Vigil 1)");
    assert_eq!(tag, "SUN1");
    let original: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM alliances WHERE universe=$1 AND tag='SONS' AND leader<>$2",
    )
    .bind(f.u.0)
    .bind(sons.0)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(original, 1);
    f.scene_until("broadcast").await;
    assert!(f.messages().await.is_empty());
    f.db.set_global_chat_enabled(f.u, true).await.unwrap();

    assert_eq!(initial["fuel_micro"], 250000 * SCALE);
    let middle = binding(&f.db, "middle", f.u).await;
    let game = GameService::new(f.db.clone());
    let view = game
        .world_query(
            principal(middle),
            WorldQuery {
                context: context(middle),
                query: WorldQueryKind::Galaxy {
                    galaxy: 1,
                    system: 50,
                },
            },
        )
        .await
        .unwrap();
    let galaxy = view.data.to_string();
    for text in ["Vigil", "the Bell", &vigil.to_string(), &bell.to_string()] {
        assert!(galaxy.contains(text), "{galaxy}");
    }
    for (name, system, position) in [("west", 1, 8), ("middle", 50, 8), ("east", 100, 8)] {
        let b = binding(&f.db, name, f.u).await;
        let home = f.body(system, position).await;
        let intent = flight(
            b,
            home,
            vigil,
            sons,
            BodyKind::Planet,
            Mission::Attack,
            ShipType::SmallCargo,
        );
        let quote = game
            .world_query(
                principal(b),
                WorldQuery {
                    context: context(b),
                    query: WorldQueryKind::FleetQuote { intent },
                },
            )
            .await
            .unwrap();
        assert!(quote.data["duration_ms"].as_i64().unwrap() > 0);
        println!("{name} -> Vigil {} ms", quote.data["duration_ms"]);
    }
    for (target, kind, mission, ship) in [
        (
            vigil,
            BodyKind::Planet,
            Mission::Espionage,
            ShipType::EspionageProbe,
        ),
        (
            bell,
            BodyKind::Moon,
            Mission::Attack,
            ShipType::LightFighter,
        ),
    ] {
        let home = f.body(50, 8).await;
        let intent = flight(middle, home, target, sons, kind, mission, ship);
        f.launch(middle, intent).await;
    }
    f.scene_until("dock").await;
    let scanned = f.status().await;
    let evidence = &scanned["installation"];
    assert_eq!(scanned["fuel_micro"], 245000 * SCALE);
    let fleet: Value = sqlx::query_scalar("SELECT data FROM mission_fleets WHERE id=$1")
        .bind(id(&evidence["fleet"]))
        .fetch_one(&f.pool)
        .await
        .unwrap();
    let eta = fleet["due_at"].as_i64().unwrap();
    assert_eq!(evidence["arrival_at"], eta);
    assert_eq!(evidence["observed_count"], 3);
    let time = chrono::DateTime::from_timestamp_millis(eta)
        .unwrap()
        .format("%H:%M:%S");
    assert!(
        f.messages()
            .await
            .contains(&format!("Tern. 3 Small Cargos. You dock at {time} UTC."))
    );
    f.db.set_global_chat_enabled(f.u, false).await.unwrap();
    f.db.set_test_time(eta).await.unwrap();
    f.settle().await;
    f.scene_until("complete").await;
    assert_eq!(f.messages().await.len(), 2);
    f.db.set_global_chat_enabled(f.u, true).await.unwrap();
    f.advance().await;
    f.advance().await;
    assert_eq!(f.status().await["installation"]["docked_at"], eta);
    assert_eq!(f.messages().await.len(), 3);
    assert_eq!(
        f.messages().await.last().unwrap(),
        "We never sent them our arrival time."
    );
    for system in [1, 100] {
        let target = f.body(system, 8).await;
        let source = Uuid::new_v4();
        let order = BellOrder::Scan { planet: target };
        f.db.opening_order(f.u, f.epoch, "recruiter", source, order.clone())
            .await
            .unwrap();
        f.settle().await;
        let receipt =
            f.db.opening_order(f.u, f.epoch, "recruiter", source, order)
                .await
                .unwrap();
        assert!(matches!(receipt.status, ReceiptStatus::Committed { .. }));
        f.db.opening_scan_returns(f.u, f.epoch, target, source)
            .await
            .unwrap();
    }
    assert_eq!(f.status().await["fuel_micro"], 235000 * SCALE);
    assert!(f.db.pending_bell_returns().await.unwrap().is_empty());
    // A real destruction order removes the scanner and never respawns it.
    let edit=serde_json::from_value(json!({"version":1,"edits":[{"op":"give","user":"middle","planet":"1:50:8","ships":{"Dreadnought":250},"resources":{"deuterium":2000000}}]})).unwrap();
    f.db.apply_world_scenario(f.u, &edit, ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap();
    let mut strike = flight(
        middle,
        f.body(50, 8).await,
        bell,
        sons,
        BodyKind::Moon,
        Mission::DestroyMoon,
        ShipType::Dreadnought,
    );
    strike.ships[0].count = 250;
    let strike = f.launch(middle, strike).await;
    let hit: i64 =
        sqlx::query_scalar("SELECT (data->>'due_at')::bigint FROM mission_fleets WHERE id=$1")
            .bind(strike)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    f.db.set_test_time(hit).await.unwrap();
    f.settle().await;
    f.advance().await;
    assert_eq!(f.status().await["moon_parent"], Value::Null);
    let source = Uuid::new_v4();
    let order = BellOrder::Scan {
        planet: f.body(100, 8).await,
    };
    f.db.opening_order(f.u, f.epoch, "recruiter", source, order.clone())
        .await
        .unwrap();
    f.settle().await;
    assert!(matches!(
        f.db.opening_order(f.u, f.epoch, "recruiter", source, order)
            .await
            .unwrap()
            .status,
        ReceiptStatus::Rejected { .. }
    ));
}

#[tokio::test]
async fn missed_transport_stays_silent_and_a_visible_human_return_can_be_intercepted_once() {
    let f = Rehearsal::new(false).await;
    f.scene_until("scan").await;
    let status = f.status().await;
    let demo = id(&status["installation"]["fleet"]);
    let dock: i64 =
        sqlx::query_scalar("SELECT (data->>'due_at')::bigint FROM mission_fleets WHERE id=$1")
            .bind(demo)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    f.db.set_test_time(dock).await.unwrap();
    f.settle().await;
    f.scene_until("silent").await;
    assert_eq!(f.messages().await.len(), 1);
    assert_eq!(
        f.status().await["installation"]["observed_count"],
        Value::Null
    );
    assert_eq!(f.status().await["fuel_micro"], 245000 * SCALE);

    let edit: WorldScenario = serde_json::from_value(json!({"version":1,"edits":[
        {"op":"give","user":"middle","planet":"1:50:8","ships":{"Battleship":100}},
        {"op":"debris","planet":"1:44:8","resources":{"metal":12000,"crystal":1000}}
    ]}))
    .unwrap();
    let operation = Uuid::new_v4();
    f.db.apply_world_scenario(f.u, &edit, ScenarioMode::Patch, operation)
        .await
        .unwrap();
    let human = binding(&f.db, "middle", f.u).await;
    let origin = f.body(50, 8).await;
    let field: Uuid = sqlx::query_scalar(
        "SELECT id FROM debris_fields WHERE universe=$1 AND data->'coordinates'->>'system'='44'",
    )
    .bind(f.u.0)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    let intent = FleetIntent {
        origin,
        destination: MissionDestination::Debris {
            coordinates: Coordinates {
                galaxy: 1,
                system: 44,
                position: 8,
            },
            field_identity: OperationId(field),
        },
        mission: Mission::Harvest,
        ships: vec![ManifestStack {
            owner: human.player,
            ship_type: ShipType::Recycler,
            count: 1,
        }],
        cargo: Resources::default(),
        keel_defenses: false,
        cargo_fill: None,
        speed_percent: 100,
        attack_group: None,
        hold_hours: None,
    };
    let fleet = f.launch(human, intent).await;
    let deadline = || {
        sqlx::query_scalar::<_, i64>(
            "SELECT (data->>'due_at')::bigint FROM mission_fleets WHERE id=$1",
        )
        .bind(fleet)
        .fetch_one(&f.pool)
    };
    f.db.set_test_time(deadline().await.unwrap()).await.unwrap();
    f.settle().await;
    let homecoming = deadline().await.unwrap();
    let scan = Uuid::new_v4();
    f.db.opening_scan_returns(f.u, f.epoch, origin, scan)
        .await
        .unwrap();
    f.settle().await;
    for _ in 0..2 {
        f.db.opening_scan_returns(f.u, f.epoch, origin, scan)
            .await
            .unwrap();
    }
    let [order] = f.db.pending_bell_returns().await.unwrap()[..] else {
        panic!("expected one return order")
    };
    f.db.advance_bell_return(order).await.unwrap();
    let launch_at: i64 =
        sqlx::query_scalar("SELECT launch_at FROM s001_bell_returns WHERE launch_source=$1")
            .bind(order)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    f.db.set_test_time(launch_at).await.unwrap();
    f.db.advance_bell_return(order).await.unwrap();
    f.settle().await;
    f.db.advance_bell_return(order).await.unwrap();
    let (state,due):(String,i64)=sqlx::query_as("SELECT r.state,(f.data->>'due_at')::bigint FROM s001_bell_returns r JOIN mission_fleets f ON f.id=r.fleet WHERE r.launch_source=$1")
        .bind(order).fetch_one(&f.pool).await.unwrap();
    assert_eq!(state, "launched");
    assert_eq!(due, homecoming + 1000);
    let letters: Vec<String> = sqlx::query_scalar(
        "SELECT body FROM conversation_messages WHERE body LIKE 'Your recyclers return%'",
    )
    .fetch_all(&f.pool)
    .await
    .unwrap();
    assert_eq!(letters.len(), 1);
    let eta = chrono::DateTime::from_timestamp_millis(homecoming)
        .unwrap()
        .format("%H:%M:%S")
        .to_string();
    assert!(letters[0].contains(&eta));
    assert_eq!(f.messages().await.len(), 1);
}

#[path = "warfare.rs"]
mod warfare;
