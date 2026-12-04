use orbit_application::*;
use orbit_engine::{WorkerId, WorldAction};
use orbit_storage_postgres::PgStore;
use sqlx::PgPool;
use uuid::Uuid;

async fn setup(limit: u32) -> (PgStore, PgPool, UniverseId) {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url).await.unwrap();
    store.migrate().await.unwrap();
    store.set_test_time(12 * 3_600_000).await.unwrap();
    let u = UniverseId(Uuid::new_v4());
    store
        .create_universe(&UniverseCreate {
            universe: u,
            immutable: UniverseImmutable::default(),
            policy: UniversePolicy {
                bots: BotPolicy {
                    display: BotDisplay::Visible,
                    version: 1,
                    enabled: true,
                    max_active: 3,
                    action_units_per_24h: Some(limit),
                },
                ..Default::default()
            },
        })
        .await
        .unwrap();
    (store, PgPool::connect(&url).await.unwrap(), u)
}
fn principal(b: Binding) -> Principal {
    Principal {
        account: b.account,
        player: b.player,
        universe: b.universe,
    }
}
fn context(b: Binding) -> QueryContext {
    QueryContext {
        binding: b,
        request_id: Uuid::new_v4(),
    }
}
fn command(b: Binding) -> CommandEnvelopeV4 {
    CommandEnvelopeV4 {
        protocol: 4,
        binding: b,
        command_id: CommandId(Uuid::new_v4()),
        command: CommandDto3::Progression(Command::World {
            action: WorldAction::RecordForegroundPresence {
                body: None,
                cause: orbit_engine::PresenceCause::GameplayGesture,
                paired_command_id: None,
            },
        }),
    }
}
fn galaxy(b: Binding) -> WorldQuery {
    WorldQuery {
        context: context(b),
        query: WorldQueryKind::Galaxy {
            galaxy: 1,
            system: 1,
        },
    }
}
fn denied<T: std::fmt::Debug>(result: Result<T, ServiceError>, code: BotDenialCode) {
    assert!(
        matches!(&result,Err(ServiceError::BotDenied(d)) if d.code==code),
        "{result:?}"
    );
}
async fn drain(store: &PgStore, u: UniverseId) {
    let game = GameService::new(store.clone());
    for _ in 0..100 {
        if matches!(
            game.step(u, WorkerId(Uuid::new_v4())).await.unwrap(),
            StepOutcome::Idle
        ) {
            return;
        }
    }
    panic!("drain");
}

#[tokio::test]
async fn identity_tokens_admission_and_policy() {
    let (store, pool, u) = setup(5).await;

    let b = store.create_bot(u, "automaton", 0).await.unwrap();
    let opening = store.bound_world(b).await.unwrap().facts.0.state;
    assert!(orbit_engine::tutorial_run(&opening, b.player).is_some());
    let world = opening.world.as_ref().unwrap();
    assert!(world.machine_players.contains(&b.player));
    assert!(!world.records.tutorial_preferences[&b.player].beginner);
    assert!(world.records.mission_sites.is_empty());

    let token = store.issue_bot_token(u, b.player).await.unwrap();
    let session = store
        .authenticate_machine(&token_digest(&token))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(session.memberships.len(), 1);
    assert_eq!(session.memberships[0].universe, u);
    assert_eq!(
        store.player_identities(u, vec![b.player]).await.unwrap()[0].kind,
        PlayerKind::Bot
    );
    assert!(store.find_credentials("automaton").await.unwrap().is_none());
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM sessions WHERE account=$1")
            .bind(b.account.0)
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
    let mut ceiling = store.universe_config(u).await.unwrap();
    ceiling.policy.max_players = Some(1);
    store.apply_universe_config(&ceiling).await.unwrap();
    assert!(matches!(
        store.create_bot(u, "blocked-by-ceiling", 0).await,
        Err(StoreError::UniverseFull)
    ));
    let mut ceiling = store.universe_config(u).await.unwrap();
    ceiling.policy.max_players = None;
    store.apply_universe_config(&ceiling).await.unwrap();
    let (other, third) = tokio::join!(
        store.create_bot(u, "second", 0),
        store.create_bot(u, "third", 0)
    );
    let other = other.unwrap();
    third.unwrap();
    assert!(
        matches!(store.create_bot(u,"fourth",0).await,Err(StoreError::BotDenied(d)) if d.code==BotDenialCode::BotCapacityReached)
    );
    let before = store.current_binding(b.account, u).await.unwrap().0;
    store.mark_bot(u, b.player, 0).await.unwrap();
    assert!(store.mark_bot(u, b.player, 1).await.is_err());
    store.revoke_bot_tokens(u, b.player).await.unwrap();
    assert!(
        store
            .authenticate_machine(&token_digest(&token))
            .await
            .unwrap()
            .is_none()
    );
    let rotated = store.issue_bot_token(u, b.player).await.unwrap();
    assert!(
        store
            .authenticate_machine(&token_digest(&rotated))
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(store.current_binding(b.account, u).await.unwrap().0, before);
    let mut policy = store.universe_config(u).await.unwrap();
    policy.policy.bots.max_active = 1;
    store.apply_universe_config(&policy).await.unwrap();
    assert!(
        store
            .apply_universe_config(&UniverseConfigDocument {
                policy: UniversePolicy {
                    bots: BotPolicy::default(),
                    ..policy.policy.clone()
                },
                ..policy.clone()
            })
            .await
            .is_err()
    );
    assert_eq!(
        store.bot_status(principal(other)).await.unwrap().state,
        "retired"
    );
    assert_eq!(
        store.bot_status(principal(b)).await.unwrap().state,
        "active"
    );
}
#[tokio::test]
async fn rolling_budget_replay_sleep_retirement_and_concurrency() {
    let (store, pool, u) = setup(2).await;
    let b = store.create_bot(u, "metered", 0).await.unwrap();
    let game = GameService::new(store.clone());
    let q = galaxy(b);
    let original = game.world_query(principal(b), q.clone()).await.unwrap();
    assert_eq!(
        serde_json::to_value(game.world_query(principal(b), q.clone()).await.unwrap()).unwrap(),
        serde_json::to_value(&original).unwrap()
    );
    let mut changed = q.clone();
    changed.query = WorldQueryKind::Galaxy {
        galaxy: 1,
        system: 2,
    };
    assert!(matches!(
        game.world_query(principal(b), changed).await,
        Err(ServiceError::Conflict)
    ));
    let (a, c) = tokio::join!(
        game.world_query(principal(b), galaxy(b)),
        game.world_query(principal(b), galaxy(b))
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(c.is_ok()), 1);
    assert_eq!(
        store.bot_status(principal(b)).await.unwrap().allowance_used,
        2
    );
    denied(
        game.world_query(principal(b), galaxy(b)).await,
        BotDenialCode::BotBudgetExhausted,
    );
    game.world_view(principal(b), context(b)).await.unwrap();
    // Sleep includes its exact start and excludes its end. Midnight gives no refill.
    store.set_test_time(BOT_DAY_MS).await.unwrap();
    denied(
        game.world_query(principal(b), q.clone()).await,
        BotDenialCode::BotSleeping,
    );
    denied(
        game.world_view(principal(b), context(b)).await,
        BotDenialCode::BotSleeping,
    );
    game.bound_settings(principal(b), context(b)).await.unwrap();
    store.set_test_time(BOT_DAY_MS + BOT_REST_MS).await.unwrap();
    denied(
        game.world_query(principal(b), galaxy(b)).await,
        BotDenialCode::BotBudgetExhausted,
    );
    store
        .set_test_time(BOT_DAY_MS + 12 * 3_600_000 - 1)
        .await
        .unwrap();
    assert_eq!(
        store
            .bot_status(principal(b))
            .await
            .unwrap()
            .allowance_available,
        0
    );
    store
        .set_test_time(BOT_DAY_MS + 12 * 3_600_000)
        .await
        .unwrap();
    assert_eq!(
        store
            .bot_status(principal(b))
            .await
            .unwrap()
            .allowance_available,
        2
    );
    let e = command(b);
    game.world_presence(principal(b), e.clone()).await.unwrap();
    drain(&store, u).await;
    let receipt = game
        .bound_receipt(principal(b), b, e.command_id)
        .await
        .unwrap();
    store
        .retire_bot(principal(b), "test retirement")
        .await
        .unwrap();
    store
        .retire_bot(principal(b), "changed retry reason")
        .await
        .unwrap();
    assert_eq!(
        store
            .bot_status(principal(b))
            .await
            .unwrap()
            .retirement_reason
            .as_deref(),
        Some("test retirement")
    );
    assert_eq!(
        serde_json::to_value(game.world_presence(principal(b), e).await.unwrap()).unwrap(),
        serde_json::to_value(receipt).unwrap()
    );
    denied(
        game.world_presence(principal(b), command(b)).await,
        BotDenialCode::BotRetired,
    );
    denied(
        game.world_view(principal(b), context(b)).await,
        BotDenialCode::BotRetired,
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM bot_retirements WHERE universe=$1")
            .bind(u.0)
            .fetch_one(&pool)
            .await
            .unwrap(),
        1
    );
}
fn bot_http_router(store: PgStore) -> axum::Router {
    use orbit_transport_http::{HttpConfig, router};
    router(
        store,
        HttpConfig {
            account_url: None,
            origin: "https://game.test".into(),
            assets: "missing".into(),
            signup: None,
            signup_per_minute: 5,
            legacy_signup_enabled: true,
            login_per_minute: 30,
            wake: None,
            observer: None,
        },
    )
}

#[tokio::test]
async fn live_operation_policy_separates_browser_and_machine_credentials_before_writing() {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use player_permissions::{AccessMode, PermissionRules};
    use serde_json::json;
    use tower::ServiceExt;

    let (store, _, u) = setup(10).await;
    let login = SessionService::new(store.clone())
        .signup(
            "permission-player",
            "test-password",
            SignupPolicy {
                universe: u,
                max_players: 99,
            },
            None,
        )
        .await
        .unwrap();
    let binding = store
        .current_binding(login.session.account, u)
        .await
        .unwrap()
        .0;
    store.mark_bot(u, binding.player, 0).await.unwrap();
    let token = store.issue_bot_token(u, binding.player).await.unwrap();
    let app = bot_http_router(store.clone());
    let preferences = |bearer: Option<&str>, count: Option<&str>| {
        let mut body = json!({"context":context(binding)});
        if let Some(count) = count {
            body["preferences"] = json!({"galaxy_probe_count":count});
        }
        let mut req = Request::post(format!("/v1/universes/{u}/player-preferences"))
            .header("content-type", "application/json")
            .header("cookie", format!("orbit_session={}", login.token))
            .header("origin", "https://game.test")
            .header("x-csrf-token", &login.session.csrf);
        if let Some(token) = bearer {
            req = req.header("authorization", format!("Bearer {token}"));
        }
        app.clone()
            .oneshot(req.body(Body::from(body.to_string())).unwrap())
    };
    assert_eq!(
        preferences(None, Some("3")).await.unwrap().status(),
        StatusCode::OK
    );
    let mut config = store.universe_config(u).await.unwrap();
    let mut player = PermissionRules::new(AccessMode::ReadWrite);
    player.overrides.insert("preferences.save".into(), false);
    config.policy.player_access.player = Some(player);
    store.apply_universe_config(&config).await.unwrap();
    assert_eq!(
        preferences(None, Some("9")).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        preferences(None, None).await.unwrap().status(),
        StatusCode::OK
    );
    assert_eq!(
        store
            .player_preferences(binding, None)
            .await
            .unwrap()
            .galaxy_probe_count,
        "3"
    );
    assert_eq!(
        preferences(Some(&token), Some("5")).await.unwrap().status(),
        StatusCode::OK
    );

    let mut config = store.universe_config(u).await.unwrap();
    config.policy.player_access.player = None;
    config.policy.player_access.programmatic = Some(PermissionRules::new(AccessMode::ReadOnly));
    store.apply_universe_config(&config).await.unwrap();
    assert_eq!(
        preferences(Some(&token), Some("8")).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        preferences(Some(&token), None).await.unwrap().status(),
        StatusCode::OK
    );
    assert_eq!(
        preferences(Some("invalid"), Some("8"))
            .await
            .unwrap()
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        store
            .player_preferences(binding, None)
            .await
            .unwrap()
            .galaxy_probe_count,
        "5"
    );
    assert_eq!(
        preferences(None, Some("8")).await.unwrap().status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn bearer_http_scope_csrf_and_marked_cookie_enforcement() {
    use http_body_util::BodyExt;
    use orbit_transport_http::test_http::{Body, Request};
    use tower::ServiceExt;
    let (store, _, u) = setup(2).await;
    let human = SessionService::new(store.clone())
        .signup(
            "migrating",
            "test-password",
            SignupPolicy {
                universe: u,
                max_players: 99,
            },
            None,
        )
        .await
        .unwrap();
    let b = store
        .current_binding(human.session.account, u)
        .await
        .unwrap()
        .0;
    store.mark_bot(u, b.player, 0).await.unwrap();
    let token = store.issue_bot_token(u, b.player).await.unwrap();
    let app = bot_http_router(store.clone());
    let response = app
        .clone()
        .oneshot(
            Request::get(format!("/v1/universes/{u}/bot-status"))
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let response = app
        .clone()
        .oneshot(
            Request::get(format!("/v1/universes/{}/bot-status", Uuid::new_v4()))
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 404);
    let stream = app
        .clone()
        .oneshot(
            Request::get(format!("/v1/universes/{u}/updates?epoch={}", b.epoch))
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(stream.status(), 200);
    store.set_test_time(BOT_DAY_MS).await.unwrap();
    tokio::time::timeout(
        std::time::Duration::from_secs(3),
        stream.into_body().collect(),
    )
    .await
    .expect("sleep closes existing stream")
    .unwrap();
    let public = format!("/v1/universes/{u}/alliances/{}", Uuid::new_v4());
    let inactive = app
        .clone()
        .oneshot(
            Request::get(&public)
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(inactive.status(), 403);
    let anonymous = app
        .clone()
        .oneshot(Request::get(public).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(anonymous.status(), 404);
    assert!(!game_catalog(&store, b).await.catalog.is_empty());
    for bearer in [false, true] {
        let mut req = Request::post(format!("/v1/universes/{u}/overview"))
            .header("content-type", "application/json");
        if bearer {
            req = req.header("authorization", format!("Bearer {token}"));
        } else {
            req = req
                .header("cookie", format!("orbit_session={}", human.token))
                .header("origin", "https://game.test")
                .header("x-csrf-token", &human.session.csrf);
        }
        let response = app
            .clone()
            .oneshot(
                req.body(Body::from(serde_json::to_vec(&context(b)).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), 403);
        let data: serde_json::Value =
            serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        assert_eq!(data["code"], "BotSleeping");
    }
    let response = app
        .clone()
        .oneshot(
            Request::post(format!("/v1/universes/{u}/bot-retire"))
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(r#"{"reason":"finished"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 204);
    store.revoke_bot_tokens(u, b.player).await.unwrap();
    let response = app
        .oneshot(
            Request::get(format!("/v1/universes/{u}/bot-status"))
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn machine_growth_and_cancellation_use_ordinary_body_participation() {
    let (store, pool, u) = setup(10).await;
    let b = store.create_bot(u, "builder", 0).await.unwrap();
    let game = GameService::new(store.clone());
    let body = BodyId(
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM bodies WHERE owner=$1")
            .bind(b.player.0)
            .fetch_one(&pool)
            .await
            .unwrap(),
    );
    let quote = game
        .progression_options(
            principal(b),
            context(b),
            QuoteRequestDto3::Progression(QuoteRequest::Upgrade {
                body,
                building: orbit_engine::Building::MetalMine,
            }),
        )
        .await
        .unwrap()
        .facts
        .inspection;
    let e = CommandEnvelopeV4 {
        protocol: 4,
        binding: b,
        command_id: CommandId(Uuid::new_v4()),
        command: CommandDto3::Progression(Command::StartUpgrade {
            body,
            building: orbit_engine::Building::MetalMine,
            expected_terms_hash: quote.terms_hash.unwrap(),
        }),
    };
    let (a, c) = tokio::join!(
        game.machine_submit(principal(b), e.clone()),
        game.machine_submit(principal(b), e.clone())
    );
    assert!(a.is_ok(), "{a:?}");
    assert!(c.is_ok(), "{c:?}");
    drain(&store, u).await;
    assert!(matches!(
        game.bound_receipt(principal(b), b, e.command_id)
            .await
            .unwrap()
            .status,
        ReceiptStatus::Committed { .. }
    ));
    assert_eq!(
        store.bot_status(principal(b)).await.unwrap().allowance_used,
        1
    );
    let operation = orbit_engine::OperationId(
        sqlx::query_scalar::<_, Uuid>(
            "SELECT id FROM constructions WHERE owner=$1 AND status='Active'",
        )
        .bind(b.player.0)
        .fetch_one(&pool)
        .await
        .unwrap(),
    );
    let cancel = CommandEnvelopeV4 {
        protocol: 4,
        binding: b,
        command_id: CommandId(Uuid::new_v4()),
        command: CommandDto3::Progression(Command::CancelConstruction { operation }),
    };
    game.machine_submit(principal(b), cancel.clone())
        .await
        .unwrap();
    drain(&store, u).await;
    assert!(matches!(
        game.bound_receipt(principal(b), b, cancel.command_id)
            .await
            .unwrap()
            .status,
        ReceiptStatus::Committed { .. }
    ));
    let rejected = CommandEnvelopeV4 {
        protocol: 4,
        binding: b,
        command_id: CommandId(Uuid::new_v4()),
        command: CommandDto3::Progression(Command::StartUpgrade {
            body,
            building: orbit_engine::Building::MetalMine,
            expected_terms_hash: Hash("0".repeat(64)),
        }),
    };
    game.machine_submit(principal(b), rejected.clone())
        .await
        .unwrap();
    drain(&store, u).await;
    assert!(matches!(
        game.bound_receipt(principal(b), b, rejected.command_id)
            .await
            .unwrap()
            .status,
        ReceiptStatus::Rejected { .. }
    ));
    assert_eq!(
        store.bot_status(principal(b)).await.unwrap().allowance_used,
        3
    );
    store
        .retire_bot_player(u, b.player, "completed")
        .await
        .unwrap();
    game.machine_submit(principal(b), e).await.unwrap();
    game.machine_submit(principal(b), cancel).await.unwrap();
    game.machine_submit(principal(b), rejected).await.unwrap();
    assert_eq!(
        store.bot_status(principal(b)).await.unwrap().allowance_used,
        3
    );
}

#[tokio::test]
async fn tactical_negative_results_social_replay_and_lowered_allowance() {
    use serde_json::json;
    let (store, _, u) = setup(3).await;
    let b = store.create_bot(u, "social", 0).await.unwrap();
    let game = GameService::new(store.clone());
    let q = WorldQuery {
        context: context(b),
        query: WorldQueryKind::ResolveDestination {
            selection: orbit_engine::DestinationSelection::BodyAt {
                coordinates: orbit_engine::Coordinates {
                    galaxy: 1,
                    system: 100,
                    position: 1,
                },
                kind: orbit_engine::BodyKind::Planet,
            },
        },
    };
    assert!(matches!(
        game.world_query(principal(b), q.clone()).await,
        Err(ServiceError::GameRejected(
            orbit_engine::GameError::NotFound
        ))
    ));
    assert!(matches!(
        game.world_query(principal(b), q).await,
        Err(ServiceError::GameRejected(
            orbit_engine::GameError::NotFound
        ))
    ));
    assert_eq!(
        store.bot_status(principal(b)).await.unwrap().allowance_used,
        1
    );
    store.set_test_time(12 * 3_600_000 + 60_000).await.unwrap();
    let social:AllianceCommandRequest=serde_json::from_value(json!({"context":context(b),"command_id":Uuid::new_v4(),"expected_revision":null,"action":{"type":"Create","name":"Machine Federation","tag":"BOT"}})).unwrap();
    let first = game
        .alliance_command(principal(b), social.clone())
        .await
        .unwrap();
    let retry = game
        .alliance_command(principal(b), social.clone())
        .await
        .unwrap();
    assert_eq!(first.alliance, retry.alliance);
    let mut policy = store.universe_config(u).await.unwrap();
    policy.policy.bots.action_units_per_24h = Some(1);
    store.apply_universe_config(&policy).await.unwrap();
    let status = store.bot_status(principal(b)).await.unwrap();
    assert_eq!(status.allowance_used, 2);
    assert_eq!(
        status.next_eligible_at,
        Some(BOT_DAY_MS + 12 * 3_600_000 + 60_000)
    );
    let mut policy = store.universe_config(u).await.unwrap();
    policy.policy.bots.enabled = false;
    store.apply_universe_config(&policy).await.unwrap();
    denied(
        game.world_view(principal(b), context(b)).await,
        BotDenialCode::BotsDisabled,
    );
    game.alliance_command(principal(b), social).await.unwrap();
    assert!(
        matches!(store.create_bot(u,"disabled",0).await,Err(StoreError::BotDenied(d)) if d.code==BotDenialCode::BotsDisabled)
    );
    game.bound_settings(principal(b), context(b)).await.unwrap();
}

async fn game_catalog(store: &PgStore, b: Binding) -> BoundCatalog {
    GameService::new(store.clone())
        .bound_catalog(principal(b), context(b))
        .await
        .unwrap()
}

#[tokio::test]
async fn scoped_replicas_share_last_unit_and_retirement_preserves_admitted_work() {
    let (store, pool, u) = setup(1).await;
    let b = store.create_bot(u, "scoped", 0).await.unwrap();
    store.prepare_scoped_runtime(u, 100).await.unwrap();
    store.activate_scoped_runtime(u).await.unwrap();
    let replica = PgStore::connect(&std::env::var("TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    let game = GameService::new(store.clone());
    let other = GameService::new(replica);
    let body = BodyId(
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM bodies WHERE owner=$1")
            .bind(b.player.0)
            .fetch_one(&pool)
            .await
            .unwrap(),
    );
    let envelope = |name: &str| CommandEnvelopeV4 {
        protocol: 4,
        binding: b,
        command_id: CommandId(Uuid::new_v4()),
        command: CommandDto3::Progression(Command::World {
            action: WorldAction::RenamePlanet {
                body,
                name: name.into(),
            },
        }),
    };
    let (a, c) = (envelope("First"), envelope("Second"));
    let (ar, cr) = tokio::join!(
        game.machine_submit(principal(b), a.clone()),
        other.machine_submit(principal(b), c.clone())
    );
    let accepted = match (ar, cr) {
        (Ok(_), Err(ServiceError::BotDenied(d))) if d.code == BotDenialCode::BotBudgetExhausted => {
            a
        }
        (Err(ServiceError::BotDenied(d)), Ok(_)) if d.code == BotDenialCode::BotBudgetExhausted => {
            c
        }
        result => panic!("{result:?}"),
    };
    store
        .retire_bot_player(u, b.player, "retire with admitted work")
        .await
        .unwrap();
    let mut idle = false;
    for _ in 0..20 {
        if matches!(
            game.step_scoped(u, WorkerId(Uuid::new_v4()), &InlineEngine)
                .await
                .unwrap(),
            StepOutcome::Idle
        ) {
            idle = true;
            break;
        }
    }
    assert!(idle);
    assert!(matches!(
        game.bound_receipt(principal(b), b, accepted.command_id)
            .await
            .unwrap()
            .status,
        ReceiptStatus::Committed { .. }
    ));
    other.machine_submit(principal(b), accepted).await.unwrap();
    assert_eq!(
        store.bot_status(principal(b)).await.unwrap().allowance_used,
        1
    );
}

#[tokio::test]
async fn human_world_reads_do_not_use_admission_and_marking_cannot_skip_metering() {
    let (store, pool, u) = setup(5).await;
    let human = SessionService::new(store.clone())
        .signup(
            "reader",
            "password",
            SignupPolicy {
                universe: u,
                max_players: 100,
            },
            None,
        )
        .await
        .unwrap();
    let b = store
        .current_binding(human.session.account, u)
        .await
        .unwrap()
        .0;
    let reader = PgStore::connect_with_limits(
        &std::env::var("TEST_DATABASE_URL").unwrap(),
        orbit_storage_postgres::PoolLimits {
            admission: 0,
            reads: 2,
            worker: 0,
            control: 2,
            refresh: 0,
        },
    )
    .await
    .unwrap();
    let game = GameService::new(reader.clone());
    let mut policy_lock = pool.begin().await.unwrap();
    sqlx::query("SELECT universe FROM universe_policies_v2 WHERE universe=$1 FOR UPDATE")
        .bind(u.0)
        .fetch_one(&mut *policy_lock)
        .await
        .unwrap();
    tokio::time::timeout(
        std::time::Duration::from_secs(2),
        game.world_query(principal(b), galaxy(b)),
    )
    .await
    .expect("human read must not wait on policy lock")
    .unwrap();
    policy_lock.rollback().await.unwrap();
    // Exercise the classification/snapshot boundary explicitly: a mark after a
    // human routing result must reject the unmetered snapshot, not leak new facts.
    assert!(reader.bot_world_query(galaxy(b)).await.unwrap().is_none());
    store.mark_bot(u, b.player, 0).await.unwrap();
    assert!(matches!(
        reader
            .bound_world_query(
                b,
                WorldQueryKind::Galaxy {
                    galaxy: 1,
                    system: 1
                }
            )
            .await,
        Err(StoreError::SnapshotRetry)
    ));
    assert_eq!(
        store.bot_status(principal(b)).await.unwrap().allowance_used,
        0
    );
    GameService::new(store.clone())
        .world_query(principal(b), galaxy(b))
        .await
        .unwrap();
    assert_eq!(
        store.bot_status(principal(b)).await.unwrap().allowance_used,
        1
    );
}

#[tokio::test]
async fn shared_report_bot_kinds_follow_redacted_ids_and_identity_option() {
    use serde_json::json;
    let (store, pool, u) = setup(5).await;
    let bot = store.create_bot(u, "MachineTarget", 0).await.unwrap();
    let auth = SessionService::new(store.clone())
        .signup(
            "publisher",
            "password",
            SignupPolicy {
                universe: u,
                max_players: 100,
            },
            None,
        )
        .await
        .unwrap();
    let b = store
        .current_binding(auth.session.account, u)
        .await
        .unwrap()
        .0;
    let game = GameService::new(store.clone());
    let id = ReportId(Uuid::new_v4());
    let event = InputId(Uuid::new_v4());
    let payload = json!({"kind":"Combat","at":1000,"participants":[{"owner":bot.player,"origin":{"Fleet":Uuid::new_v4()},"side":"Defender","units":[],"technology":[0,0,0]}],"outcome":"Draw"});
    let report = orbit_engine::MissionReport {
        id,
        event,
        kind: "Combat".into(),
        at: 1000,
        fleet: None,
        rules_hash: store.load_rules(u).await.unwrap().hash.clone(),
        payloads: std::collections::BTreeMap::from([(b.player, payload)]),
    };
    sqlx::query("INSERT INTO mission_reports(universe,id,event,kind,at_ms,data) VALUES($1,$2,$3,'Combat',1000,$4)").bind(u.0).bind(id.0).bind(event.0).bind(sqlx::types::Json(report)).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO mission_report_recipients(report,recipient,created_revision) VALUES($1,$2,1)",
    )
    .bind(id.0)
    .bind(b.player.0)
    .execute(&pool)
    .await
    .unwrap();
    for visible in [true, false] {
        let token = game
            .report_share(
                principal(b),
                id,
                ReportShareRequest {
                    context: context(b),
                    action: ReportShareAction::Create {
                        options: ReportShareOptions {
                            include_identity: visible,
                            include_coordinates: false,
                        },
                    },
                },
            )
            .await
            .unwrap()
            .token
            .unwrap();
        let shared = game.shared_report(token).await.unwrap();
        let local = shared.payload["participants"][0]["owner"].as_str().unwrap();
        assert!(local.starts_with("participant-"));
        assert!(
            !serde_json::to_string(&shared)
                .unwrap()
                .contains(&bot.player.to_string())
        );
        if visible {
            assert_eq!(shared.player_kinds.get(local), Some(&PlayerKind::Bot));
            // Already-published links follow the current policy without republishing.
            for (display, expected) in [
                (BotDisplay::Hidden, PlayerKind::Human),
                (BotDisplay::Visible, PlayerKind::Bot),
            ] {
                let mut desired = store.universe_config(u).await.unwrap();
                desired.policy.bots.display = display;
                store.apply_universe_config(&desired).await.unwrap();
                let refreshed = game.shared_report(token).await.unwrap();
                assert_eq!(refreshed.player_kinds.get(local), Some(&expected));
                assert_eq!(refreshed.player_names, shared.player_names);
                assert_eq!(refreshed.payload, shared.payload);
            }
            assert_eq!(
                shared.player_names.get(local).map(String::as_str),
                Some("machinetarget")
            );
        } else {
            assert!(shared.player_kinds.is_empty());
            assert!(
                !shared
                    .player_names
                    .values()
                    .any(|name| name == "machinetarget")
            );
        }
        game.report_share(
            principal(b),
            id,
            ReportShareRequest {
                context: context(b),
                action: ReportShareAction::Revoke,
            },
        )
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn observed_coordinate_destinations_authorize_quotes_without_free_scanning() {
    use orbit_engine::{Coordinates, DestinationSelection, FleetIntent};
    use serde_json::json;
    let (store, pool, u) = setup(100).await;
    let b = store.create_bot(u, "colonist", 0).await.unwrap();
    let other = store.create_bot(u, "other-colonist", 0).await.unwrap();
    let game = GameService::new(store.clone());
    let body: Uuid = sqlx::query_scalar("SELECT id FROM bodies WHERE owner=$1")
        .bind(b.player.0)
        .fetch_one(&pool)
        .await
        .unwrap();
    let other_body: Uuid = sqlx::query_scalar("SELECT id FROM bodies WHERE owner=$1")
        .bind(other.player.0)
        .fetch_one(&pool)
        .await
        .unwrap();
    let coordinates = Coordinates {
        galaxy: 1,
        system: 100,
        position: 8,
    };
    let mut intent: FleetIntent = serde_json::from_value(json!({
        "origin":body,"destination":{"type":"EmptyPosition","coordinates":coordinates,"slot_revision":"0"},
        "mission":"Colonize","ships":[{"owner":b.player,"ship_type":"ColonyShip","count":"1"}],
        "cargo":{"metal":"0","crystal":"0","deuterium":"0"},"speed_percent":100
    })).unwrap();
    let query = |intent: &FleetIntent| WorldQueryKind::FleetQuote {
        intent: intent.clone(),
    };
    assert!(matches!(
        store.bound_world_query(b, query(&intent)).await,
        Err(StoreError::NotFound)
    ));
    assert!(matches!(
        store
            .bound_world_query(
                b,
                WorldQueryKind::FleetEstimate {
                    intent: intent.clone()
                }
            )
            .await,
        Err(StoreError::NotFound)
    ));
    let resolved = game
        .world_query(
            principal(b),
            WorldQuery {
                context: context(b),
                query: WorldQueryKind::ResolveDestination {
                    selection: DestinationSelection::EmptyPositionAt { coordinates },
                },
            },
        )
        .await
        .unwrap();
    intent.destination = serde_json::from_value(resolved.data.clone()).unwrap();
    // Exercise the real persisted observation and scoped quote loading. The bot
    // still needs to buy a ship before the engine can approve a launch.
    store.bound_world_query(b, query(&intent)).await.unwrap();
    store
        .bound_world_query(
            b,
            WorldQueryKind::FleetEstimate {
                intent: intent.clone(),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        store.bot_status(principal(b)).await.unwrap().allowance_used,
        1
    );
    let mut unseen = intent.clone();
    unseen.destination = serde_json::from_value(json!({"type":"EmptyPosition",
        "coordinates":{"galaxy":1,"system":100,"position":9},"slot_revision":"0"}))
    .unwrap();
    assert!(matches!(
        store.bound_world_query(b, query(&unseen)).await,
        Err(StoreError::NotFound)
    ));
    let mut foreign = intent.clone();
    foreign.origin = BodyId(other_body);
    foreign.ships[0].owner = other.player;
    assert!(matches!(
        store.bound_world_query(other, query(&foreign)).await,
        Err(StoreError::NotFound)
    ));
    assert_eq!(
        store
            .bot_status(principal(other))
            .await
            .unwrap()
            .allowance_used,
        0
    );
    assert_eq!(
        store.bot_status(principal(b)).await.unwrap().allowance_used,
        1
    );
}

#[tokio::test]
async fn depot_admission_waits_for_social_lock_before_locking_bot_identity() {
    use orbit_engine::{BodyId, DepotSupplyIntent, FleetId, Hash, PresenceCause};
    let (store, pool, u) = setup(100).await;
    let b = store.create_bot(u, "supply-lock-order", 0).await.unwrap();
    store.prepare_scoped_runtime(u, 100).await.unwrap();
    store.activate_scoped_runtime(u).await.unwrap();
    let snapshot = store.bound_world(b).await.unwrap().facts.0;
    let body: BodyId = snapshot
        .state
        .bodies
        .values()
        .find(|body| body.owner == b.player)
        .unwrap()
        .id;
    let id = CommandId(Uuid::new_v4());
    let pair = ForegroundAction {
        presence: CommandEnvelopeV4 {
            protocol: 4,
            binding: b,
            command_id: CommandId(Uuid::new_v4()),
            command: CommandDto3::Progression(Command::World {
                action: WorldAction::RecordForegroundPresence {
                    body: Some(body),
                    cause: PresenceCause::GameplayGesture,
                    paired_command_id: Some(id),
                },
            }),
        },
        gameplay: CommandEnvelopeV4 {
            protocol: 4,
            binding: b,
            command_id: id,
            command: CommandDto3::Progression(Command::World {
                action: WorldAction::SupplyHoldingFleet {
                    intent: DepotSupplyIntent {
                        source_planet: body,
                        fleet: FleetId(Uuid::new_v4()),
                        deuterium: 1_000_000,
                    },
                    expected_terms_hash: Hash("0".repeat(64)),
                },
            }),
        },
    };
    let mut social = pool.begin().await.unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *social)
        .await
        .unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1,19))")
        .bind(format!("alliances:{u}:{}", b.epoch))
        .execute(&mut *social)
        .await
        .unwrap();
    let admission_store = store.clone();
    let admission = tokio::spawn(async move { admission_store.bound_admit4(pair).await });
    // Observe the actual database wait, rather than relying on a scheduling sleep.
    let started = std::time::Instant::now();
    loop {
        let waiting: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) AND query LIKE '%pg_advisory_xact_lock%')")
            .bind(pid).fetch_one(&pool).await.unwrap();
        if waiting {
            break;
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "admission did not reach the social lock"
        );
        tokio::task::yield_now().await;
    }
    // Social commands hold this lock first, then charge bot participation. This
    // must succeed while the fleet admission is waiting, or their locks invert.
    sqlx::query(
        "SELECT player FROM bot_participation WHERE universe=$1 AND player=$2 FOR UPDATE NOWAIT",
    )
    .bind(u.0)
    .bind(b.player.0)
    .fetch_one(&mut *social)
    .await
    .unwrap();
    social.commit().await.unwrap();
    admission.await.unwrap().unwrap();
}

#[tokio::test]
async fn display_policy_is_live_universe_scoped_and_preserves_machine_participation() {
    let (store, pool, u) = setup(5).await;
    let bot = store.create_bot(u, "display-machine", 0).await.unwrap();
    let (_, _, other_u) = setup(5).await;
    let other = store.create_bot(other_u, "display-other", 0).await.unwrap();
    // Retained JSON has no display field; both configuration and public reads default visible.
    sqlx::query("UPDATE universe_policies_v2 SET bots=bots-'display' WHERE universe=$1")
        .bind(u.0)
        .execute(&pool)
        .await
        .unwrap();
    let original = store.universe_config(u).await.unwrap();
    assert_eq!(original.policy.bots.display, BotDisplay::Visible);
    assert_eq!(
        store.player_identities(u, vec![bot.player]).await.unwrap()[0].kind,
        PlayerKind::Bot
    );
    let token = store.issue_bot_token(u, bot.player).await.unwrap();
    for (display, expected) in [
        (BotDisplay::Hidden, PlayerKind::Human),
        (BotDisplay::Visible, PlayerKind::Bot),
    ] {
        let mut desired = store.universe_config(u).await.unwrap();
        desired.policy.bots.display = display;
        let applied = store.apply_universe_config(&desired).await.unwrap();
        assert!(applied.changed);
        assert_eq!(applied.document.base_revision, desired.base_revision + 1);
        assert!(!store.apply_universe_config(&desired).await.unwrap().changed);
        assert_eq!(
            store.universe_config(u).await.unwrap().policy.bots.display,
            display
        );
        assert_eq!(
            store.player_identities(u, vec![bot.player]).await.unwrap()[0].kind,
            expected
        );
        assert_eq!(
            store
                .player_identities(other_u, vec![other.player])
                .await
                .unwrap()[0]
                .kind,
            PlayerKind::Bot
        );
        assert!(
            store
                .authenticate_machine(&token_digest(&token))
                .await
                .unwrap()
                .is_some()
        );
        let status = store.bot_status(principal(bot)).await.unwrap();
        assert_eq!(status.retired_at, None);
        assert_eq!(status.policy.display, display);
        assert_eq!(status.policy.action_units_per_24h, Some(5));
    }
}

#[tokio::test]
async fn alliance_media_reservations_charge_once_and_respect_machine_policy() {
    let (store, _pool, u) = setup(2).await;
    let b = store.create_bot(u, "media-bot", 0).await.unwrap();
    let alliance = store
        .alliance_command(AllianceCommandRequest {
            context: context(b),
            command_id: Uuid::new_v4(),
            expected_revision: None,
            action: AllianceAction::Create {
                name: "Media Machines".into(),
                tag: "MED".into(),
            },
        })
        .await
        .unwrap()
        .alliance
        .unwrap();
    let id = Uuid::new_v4();
    let begin = || {
        MediaOperation::User(AllianceMediaAction::Begin {
            media_id: id,
            filename: "crest.png".into(),
            bytes: 100,
        })
    };
    store.alliance_media(b, alliance, begin()).await.unwrap();
    store.alliance_media(b, alliance, begin()).await.unwrap();
    assert_eq!(
        store.bot_status(principal(b)).await.unwrap().allowance_used,
        2
    );
    assert!(
        matches!(store.alliance_media(b,alliance,MediaOperation::User(AllianceMediaAction::Begin{media_id:Uuid::new_v4(),filename:"other.png".into(),bytes:100})).await,Err(StoreError::BotDenied(d)) if d.code==BotDenialCode::BotBudgetExhausted)
    );
    let mut policy = store.universe_config(u).await.unwrap();
    policy.policy.bots.enabled = false;
    store.apply_universe_config(&policy).await.unwrap();
    assert!(
        matches!(store.alliance_media(b,alliance,MediaOperation::Authorize{media_id:id}).await,Err(StoreError::BotDenied(d)) if d.code==BotDenialCode::BotsDisabled)
    );
}

#[path = "bots/player_api_keys.rs"]
mod player_api_keys;
