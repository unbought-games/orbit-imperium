use super::*;

async fn account_id(pool: &sqlx::PgPool, name: &str) -> AccountId {
    AccountId(
        sqlx::query_scalar("SELECT id FROM accounts WHERE name=$1")
            .bind(name)
            .fetch_one(pool)
            .await
            .unwrap(),
    )
}

async fn player_view(store: &PgStore, u: UniverseId, account: AccountId) -> Value {
    let game = GameService::new(store.clone());
    let binding = game
        .current_binding(account, u, Uuid::new_v4())
        .await
        .unwrap()
        .binding;
    let principal = Principal {
        account,
        player: binding.player,
        universe: u,
    };
    let view = game
        .world_view(
            principal,
            QueryContext {
                binding,
                request_id: Uuid::new_v4(),
            },
        )
        .await
        .unwrap();
    serde_json::to_value(view.facts).unwrap()
}

#[tokio::test]
async fn ban_history_retains_private_decisions_after_lift_and_expiry_in_one_universe() {
    let (store, pool) = fresh().await;
    let u = world(&store).await;
    let other = UniverseId(Uuid::new_v4());
    let mut second_world = document(json!([{"op":"add-player","user":"user","planet":"1:50:8"}]));
    second_world.name = Some("Other universe".into());
    store
        .apply_world_scenario(other, &second_world, ScenarioMode::Create, Uuid::new_v4())
        .await
        .unwrap();
    let account = account_id(&pool, "user").await;
    let scout = account_id(&pool, "scout").await;
    let start = 1_790_000_000_000i64;
    let first = document(
        json!([{"op":"ban","user":"user","duration":"1h","reason":"First reason","category":"bashing","operator_notes":"Private case 418"}]),
    );
    let operation = Uuid::new_v4();
    let receipt = store
        .apply_world_scenario(u, &first, ScenarioMode::Patch, operation)
        .await
        .unwrap();
    let owner = player_view(&store, u, account).await;
    assert_eq!(owner["vacation"]["gameplay_ban_reason"], "First reason");
    assert!(!owner.to_string().contains("Private case 418"));
    for stranger in [
        player_view(&store, other, account).await,
        player_view(&store, u, scout).await,
    ] {
        assert!(!stranger.to_string().contains("First reason"));
        assert!(!stranger.to_string().contains("Private case 418"));
    }
    assert_eq!(
        store.ban_history(other, "user").await.unwrap()["history"],
        json!([])
    );
    let empty_counts = json!({"bashing":0,"harassment":0,"inappropriate_content":0});
    assert_eq!(
        store.ban_history(other, "user").await.unwrap()["offense_counts"],
        empty_counts
    );
    assert_eq!(
        store.ban_history(u, "scout").await.unwrap()["offense_counts"],
        empty_counts
    );
    let player = store.current_binding(account, u).await.unwrap().0.player;
    assert_eq!(
        store.ban_offense_counts(u, player).await.unwrap()[&BanCategory::Bashing],
        1
    );
    let mut changed = first.clone();
    changed.edits[0].operator_notes = Some("New notes".into());
    assert!(
        store
            .apply_world_scenario(u, &changed, ScenarioMode::Patch, operation)
            .await
            .is_err()
    );

    let second = document(json!([
        {"op":"unban","user":"user"},
        {"op":"ban","user":"user","duration":"1h","reason":"Another attack violation","category":"bashing"},
        {"op":"ban","user":"user","duration":"2s","reason":"Second reason","category":"harassment"}
    ]));
    let second_id = Uuid::new_v4();
    store
        .apply_world_scenario(u, &second, ScenarioMode::Patch, second_id)
        .await
        .unwrap();
    assert_eq!(
        player_view(&store, u, account).await["vacation"]["gameplay_ban_reason"],
        "Second reason"
    );
    store.set_test_time(start + 2000).await.unwrap();
    assert_eq!(
        store
            .apply_world_scenario(u, &first, ScenarioMode::Patch, operation)
            .await
            .unwrap(),
        receipt
    );
    let expired = player_view(&store, u, account).await;
    assert!(expired["vacation"].get("gameplay_ban_reason").is_none());
    let history = store.ban_history(u, "UsEr").await.unwrap();
    let entries = history["history"].as_array().unwrap();
    assert_eq!(entries.len(), 4);
    assert_eq!(
        history["offense_counts"],
        json!({"bashing":2,"harassment":1,"inappropriate_content":0})
    );
    assert_eq!(
        entries[0],
        json!({"op":"ban","applied_at":start,"operation_id":operation,"until":start+3_600_000,"reason":"First reason","category":"bashing","operator_notes":"Private case 418","force_vacation":false})
    );
    assert_eq!(entries[1]["op"], "unban");
    assert_eq!(entries[1]["until"], start + 3_600_000);
    assert_eq!(entries[1]["category"], "bashing");
    assert_eq!(entries[2]["category"], "bashing");
    assert_eq!(entries[3]["category"], "harassment");
    assert_eq!(entries[3]["operation_id"], json!(second_id));
    assert_eq!(entries[3]["reason"], "Second reason");
    assert_eq!(entries[3]["until"], start + 2000);
    assert!(entries[3]["operator_notes"].is_null());
}

#[tokio::test]
async fn legacy_ban_replays_without_inventing_a_reason_but_new_bans_require_one() {
    let (store, pool) = fresh().await;
    let u = world(&store).await;
    let at = 1_790_000_000_000i64;
    let operation = Uuid::new_v4();
    let request =
        json!({"version":1,"edits":[{"op":"ban","user":"user","duration":"1h","returning":false}]});
    let legacy: WorldScenario = serde_json::from_value(request.clone()).unwrap();
    let receipt = json!({"universe":u,"operation_id":operation,"edits":[{"op":"ban","user":"user","affected_players":1,"planet":null,"events":[]}]});
    sqlx::query("INSERT INTO world_edit_receipts(universe,operation_id,request_hash,result,applied_at) VALUES ($1,$2,$3,$4,$5)")
        .bind(u.0).bind(operation).bind(hash(&(request, "Patch")).0).bind(&receipt).bind(at).execute(&pool).await.unwrap();
    sqlx::query("UPDATE player_policies SET data=data || jsonb_build_object('gameplay_ban_until',$2::bigint)
        WHERE universe=$1 AND id=(SELECT player FROM universe_memberships JOIN accounts ON accounts.id=account WHERE universe=$1 AND name='user')")
        .bind(u.0).bind(at+3_600_000).execute(&pool).await.unwrap();
    assert_eq!(
        store
            .apply_world_scenario(u, &legacy, ScenarioMode::Patch, operation)
            .await
            .unwrap(),
        receipt
    );
    for reason in [None, Some(" \n\t ".into())] {
        let mut missing = legacy.clone();
        missing.edits[0].reason = reason;
        let error = store
            .apply_world_scenario(u, &missing, ScenarioMode::Patch, Uuid::new_v4())
            .await
            .unwrap_err();
        assert!(error.to_string().contains("player-facing reason"));
    }
    let mut uncategorized = legacy.clone();
    uncategorized.edits[0].reason = Some("Repeated attacks".into());
    let error = store
        .apply_world_scenario(u, &uncategorized, ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap_err();
    assert!(error.to_string().contains("requires a category"));
    let account = account_id(&pool, "user").await;
    let view = player_view(&store, u, account).await;
    assert_eq!(view["vacation"]["gameplay_ban_until"], at + 3_600_000);
    assert!(view["vacation"].get("gameplay_ban_reason").is_none());
    let history = store.ban_history(u, "user").await.unwrap();
    assert_eq!(history["history"].as_array().unwrap().len(), 1);
    assert!(history["history"][0]["reason"].is_null());
    assert!(history["history"][0]["category"].is_null());
    assert_eq!(
        history["offense_counts"],
        json!({"bashing":0,"harassment":0,"inappropriate_content":0})
    );
    let recipe = store.export_world_scenario(u).await.unwrap();
    let exported = recipe.edits.iter().find(|e| e.op == "ban").unwrap();
    assert_eq!(
        exported.reason.as_deref(),
        Some("No reason was recorded for the original ban.")
    );
    assert!(exported.operator_notes.is_none());
    assert_eq!(exported.category, None);
}

#[tokio::test]
async fn committed_battle_counts_existing_contacts_and_prior_bashing_bans_once() {
    let (store, pool) = fresh().await;
    let u = UniverseId(Uuid::new_v4());
    let start = 1_790_000_000_000i64;
    let mut edits = vec![
        json!({"op":"add-player","user":"alice","password":"password","planet":"1:1:8"}),
        json!({"op":"add-player","user":"bob","password":"password","planet":"1:2:8"}),
        json!({"op":"set","user":"alice","planet":"1:1:8","ships":{"lightfighter":10},"resources":{"deuterium":100000},"research":{"computertechnology":8}}),
        json!({"op":"set","user":"bob","research":{"computertechnology":8}}),
    ];
    for _ in 0..3 {
        edits.push(json!({"op":"ban","user":"alice","duration":"1h","reason":"Previous offense","category":"bashing"}));
        edits.push(json!({"op":"unban","user":"alice"}));
    }
    store
        .apply_world_scenario(
            u,
            &document(json!(edits)),
            ScenarioMode::Create,
            Uuid::new_v4(),
        )
        .await
        .unwrap();
    store.set_test_time(start + 1_000).await.unwrap();
    let attacks = document(json!([
        {"op":"attack","user":"alice","from":"1:1:8","planet":"1:2:8","arrives_in":"30s"},
        {"op":"attack","user":"alice","from":"1:1:8","planet":"1:2:8","arrives_in":"40s"},
        {"op":"attack","user":"alice","from":"1:1:8","planet":"1:2:8","arrives_in":"50s"},
        {"op":"attack","user":"alice","from":"1:1:8","planet":"1:2:8","arrives_in":"60s"}
    ]));
    store
        .apply_world_scenario(u, &attacks, ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap();
    let (owner,target,epoch):(Uuid,Uuid,Uuid) = sqlx::query_as("SELECT f.owner,(f.data->'intent'->'destination'->>'id')::uuid,u.epoch FROM mission_fleets f JOIN universes u ON u.id=f.universe WHERE f.universe=$1 LIMIT 1")
        .bind(u.0).fetch_one(&pool).await.unwrap();
    let game = GameService::new(store.clone());
    let account = account_id(&pool, "alice").await;
    let binding = game
        .current_binding(account, u, Uuid::new_v4())
        .await
        .unwrap()
        .binding;
    let principal = Principal {
        account,
        player: binding.player,
        universe: u,
    };
    let intent: sqlx::types::Json<FleetIntent> =
        sqlx::query_scalar("SELECT data->'intent' FROM mission_fleets WHERE universe=$1 LIMIT 1")
            .bind(u.0)
            .fetch_one(&pool)
            .await
            .unwrap();
    let query = || WorldQuery {
        context: QueryContext {
            binding,
            request_id: Uuid::new_v4(),
        },
        query: WorldQueryKind::FleetQuote {
            intent: intent.0.clone(),
        },
    };
    assert!(
        game.world_query(principal, query())
            .await
            .unwrap()
            .data
            .get("bashing_warning")
            .is_none()
    );
    for n in 0..5 {
        let event = Uuid::new_v4();
        let audit = json!({"kind":"AttackEvidence","battle_or_destruction_id":event,"attacker":owner,"target_body":target,"epoch":epoch,"at_ms":start-100+n});
        // A historical group battle stored one evidence record per participating fleet.
        sqlx::query(
            "INSERT INTO world_evidence(universe,input,deltas,audits) VALUES($1,$2,'[]',$3)",
        )
        .bind(u.0)
        .bind(event)
        .bind(json!([audit, audit]))
        .execute(&pool)
        .await
        .unwrap();
    }
    let warning = game.world_query(principal, query()).await.unwrap();
    assert!(
        warning.data["bashing_warning"]["rule"]
            .as_str()
            .unwrap()
            .contains("rolling 24 hours")
    );
    for (elapsed, expected_count) in [(31_000, 3), (41_000, 4), (51_000, 4)] {
        store.set_test_time(start + elapsed).await.unwrap();
        settle_due_battles(&game, u).await;
        assert_eq!(
            store.ban_offense_counts(u, PlayerId(owner)).await.unwrap()[&BanCategory::Bashing],
            expected_count
        );
    }
    let saved: sqlx::types::Json<PlayerPolicy> =
        sqlx::query_scalar("SELECT data FROM player_policies WHERE universe=$1 AND id=$2")
            .bind(u.0)
            .bind(owner)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(saved.gameplay_ban_until, Some(start + 41_000 + 7 * DAY_MS));
    assert!(!saved.vacation.is_active());
    let history = store.ban_history(u, "alice").await.unwrap();
    let decision = history["history"].as_array().unwrap().last().unwrap();
    assert_eq!(decision["category"], "bashing");
    assert_eq!(decision["force_vacation"], false);
    assert!(decision["reason"].as_str().unwrap().contains("1:2:8"));

    // Lifting the ban while an old fleet is outbound must not convert that
    // fleet into a fresh offense. The next launch is subject to enforcement.
    store
        .apply_world_scenario(
            u,
            &document(json!([{"op":"unban","user":"alice"}])),
            ScenarioMode::Patch,
            Uuid::new_v4(),
        )
        .await
        .unwrap();
    store.set_test_time(start + 61_000).await.unwrap();
    settle_due_battles(&game, u).await;
    assert_eq!(
        store.ban_offense_counts(u, PlayerId(owner)).await.unwrap()[&BanCategory::Bashing],
        4
    );
    store.apply_world_scenario(u, &document(json!([{"op":"attack","user":"alice","from":"1:1:8","planet":"1:2:8","arrives_in":"5s"}])), ScenarioMode::Patch, Uuid::new_v4()).await.unwrap();
    store.set_test_time(start + 66_000).await.unwrap();
    settle_due_battles(&game, u).await;
    assert_eq!(
        store.ban_offense_counts(u, PlayerId(owner)).await.unwrap()[&BanCategory::Bashing],
        5
    );
}

async fn settle_due_battles(game: &GameService<PgStore>, u: UniverseId) {
    loop {
        match game.step(u, WorkerId(Uuid::new_v4())).await.unwrap() {
            StepOutcome::Idle => break,
            StepOutcome::Committed { .. } => (),
            other => panic!("unexpected battle worker outcome: {other:?}"),
        }
    }
}

#[tokio::test]
async fn wartime_hits_survive_peace_and_stay_out_of_the_next_peacetime_ban() {
    let (store, pool) = fresh().await;
    let u = UniverseId(Uuid::new_v4());
    let start = 1_790_000_000_000i64 + DAY_MS;
    let doc = document(json!([
        {"op":"add-player","user":"alice","password":"password","planet":"1:1:8"},
        {"op":"add-player","user":"bob","password":"password","planet":"1:2:8"},
        {"op":"set","user":"alice","planet":"1:1:8","ships":{"lightfighter":10},"resources":{"deuterium":100000},"research":{"computertechnology":8}},
        {"op":"set","user":"bob","research":{"computertechnology":8}}
    ]));
    store
        .apply_world_scenario(u, &doc, ScenarioMode::Create, Uuid::new_v4())
        .await
        .unwrap();
    let game = GameService::new(store.clone());
    let account = account_id(&pool, "alice").await;
    let binding = game
        .current_binding(account, u, Uuid::new_v4())
        .await
        .unwrap()
        .binding;
    let principal = Principal {
        account,
        player: binding.player,
        universe: u,
    };
    let bob = game
        .current_binding(account_id(&pool, "bob").await, u, Uuid::new_v4())
        .await
        .unwrap()
        .binding;
    let command = |binding, action, expected_revision| AllianceCommandRequest {
        context: QueryContext {
            binding,
            request_id: Uuid::new_v4(),
        },
        command_id: Uuid::new_v4(),
        action,
        expected_revision,
    };
    let red = store
        .alliance_command(command(
            binding,
            AllianceAction::Create {
                name: "Red Alliance".into(),
                tag: "RED".into(),
            },
            None,
        ))
        .await
        .unwrap();
    let blue = store
        .alliance_command(command(
            bob,
            AllianceAction::Create {
                name: "Blue Alliance".into(),
                tag: "BLUE".into(),
            },
            None,
        ))
        .await
        .unwrap();
    let sides = (red.alliance.unwrap(), blue.alliance.unwrap());
    let declared = store
        .alliance_command(command(
            binding,
            AllianceAction::DeclareWar {
                alliance: sides.0,
                opponent: sides.1,
            },
            red.revision,
        ))
        .await
        .unwrap();
    store.set_test_time(start).await.unwrap();
    store
        .apply_world_scenario(
            u,
            &document(json!([
                {"op":"attack","user":"alice","from":"1:1:8","planet":"1:2:8","arrives_in":"10s"}
            ])),
            ScenarioMode::Patch,
            Uuid::new_v4(),
        )
        .await
        .unwrap();
    let own = store
        .alliance_query(AllianceQueryRequest {
            context: QueryContext {
                binding,
                request_id: Uuid::new_v4(),
            },
            query: AllianceQuery::Mine,
        })
        .await
        .unwrap()
        .alliance
        .unwrap();
    assert_eq!(own.war_departure_count, 1);
    let war = own.wars[0].id;
    let intent: sqlx::types::Json<FleetIntent> =
        sqlx::query_scalar("SELECT data->'intent' FROM mission_fleets WHERE universe=$1 LIMIT 1")
            .bind(u.0)
            .fetch_one(&pool)
            .await
            .unwrap();
    let MissionDestination::Body { id: target, .. } = intent.destination else {
        panic!("body target")
    };
    for n in 0..5 {
        let event = Uuid::new_v4();
        let audit = json!({"kind":"AttackEvidence","attacker":binding.player,"target_body":target,"epoch":binding.epoch,"at_ms":start-100+n});
        sqlx::query(
            "INSERT INTO world_evidence(universe,input,deltas,audits) VALUES($1,$2,'[]',$3)",
        )
        .bind(u.0)
        .bind(event)
        .bind(json!([audit]))
        .execute(&pool)
        .await
        .unwrap();
    }
    let query = || WorldQuery {
        context: QueryContext {
            binding,
            request_id: Uuid::new_v4(),
        },
        query: WorldQueryKind::FleetQuote {
            intent: intent.0.clone(),
        },
    };
    let quote = game.world_query(principal, query()).await.unwrap();
    let quote = &quote.data;
    assert!(quote.get("bashing_warning").is_none());
    let gameplay = CommandEnvelopeV4 {
        protocol: 4,
        binding,
        command_id: CommandId(Uuid::new_v4()),
        command: CommandDto3::Progression(Command::World {
            action: WorldAction::LaunchFleet {
                intent: intent.0.clone(),
                expected_terms_hash: serde_json::from_value(quote["terms_hash"].clone()).unwrap(),
            },
        }),
    };
    let presence = CommandEnvelopeV4 {
        protocol: 4,
        binding,
        command_id: CommandId(Uuid::new_v4()),
        command: CommandDto3::Progression(Command::World {
            action: WorldAction::RecordForegroundPresence {
                body: Some(intent.origin),
                cause: PresenceCause::GameplayGesture,
                paired_command_id: Some(gameplay.command_id),
            },
        }),
    };
    game.world_submit(principal, ForegroundAction { presence, gameplay })
        .await
        .unwrap();
    settle_due_battles(&game, u).await;
    let (protected, last_due): (i64,i64) = sqlx::query_as("SELECT count(*), max((data->>'due_at')::bigint) FROM mission_fleets WHERE universe=$1 AND data->'war_launch'->>'war'=$2")
        .bind(u.0).bind(war.to_string()).fetch_one(&pool).await.unwrap();
    assert_eq!(
        protected, 2,
        "both normal dispatch and scripted flight recorded their wartime launch"
    );
    // Surrender is committed in the very same clock millisecond as the launches.
    // Both fleets were already in flight, even though their timestamp equals ends_at.
    store
        .alliance_command(command(
            binding,
            AllianceAction::SurrenderWar {
                alliance: sides.0,
                war,
            },
            declared.revision,
        ))
        .await
        .unwrap();
    store.set_test_time(last_due + 1000).await.unwrap();
    settle_due_battles(&game, u).await;
    assert_eq!(
        store.ban_offense_counts(u, binding.player).await.unwrap()[&BanCategory::Bashing],
        0
    );
    let exempt: i64 = sqlx::query_scalar("SELECT count(*) FROM world_evidence e CROSS JOIN LATERAL jsonb_array_elements(e.audits) item WHERE e.universe=$1 AND item->>'exempt_war'=$2")
        .bind(u.0).bind(war.to_string()).fetch_one(&pool).await.unwrap();
    assert_eq!(exempt, 2);
    assert!(
        game.world_query(principal, query())
            .await
            .unwrap()
            .data
            .get("bashing_warning")
            .is_none()
    );
    store
        .apply_world_scenario(
            u,
            &document(json!([
                {"op":"attack","user":"alice","from":"1:1:8","planet":"1:2:8","arrives_in":"5s"},
                {"op":"attack","user":"alice","from":"1:1:8","planet":"1:2:8","arrives_in":"10s"}
            ])),
            ScenarioMode::Patch,
            Uuid::new_v4(),
        )
        .await
        .unwrap();
    store.set_test_time(last_due + 6000).await.unwrap();
    settle_due_battles(&game, u).await;
    assert_eq!(
        store.ban_offense_counts(u, binding.player).await.unwrap()[&BanCategory::Bashing],
        0
    );
    store.set_test_time(last_due + 11000).await.unwrap();
    settle_due_battles(&game, u).await;
    assert_eq!(
        store.ban_offense_counts(u, binding.player).await.unwrap()[&BanCategory::Bashing],
        1
    );
}
