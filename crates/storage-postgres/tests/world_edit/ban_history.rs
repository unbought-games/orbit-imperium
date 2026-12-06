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
