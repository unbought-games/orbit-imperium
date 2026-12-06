use super::*;
use axum::{Router, body::Body, http::Request};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

#[derive(Clone, Copy)]
enum Auth<'a> {
    Session(&'a LoginResult),
    Key(&'a str),
}

async fn call(
    app: &Router,
    auth: Auth<'_>,
    method: &str,
    path: &str,
    body: Value,
    status: u16,
) -> Value {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json");
    request = match auth {
        Auth::Session(login) => request
            .header("cookie", format!("orbit_session={}", login.token))
            .header("origin", "https://game.test")
            .header("x-csrf-token", &login.session.csrf),
        Auth::Key(secret) => request.header("authorization", format!("Bearer {secret}")),
    };
    if path == "/mcp" {
        request = request
            .header("host", "game.test")
            .header("accept", "application/json, text/event-stream")
            .header("mcp-protocol-version", "2025-11-25");
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), status, "{method} {path}");
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    }
}

async fn spy_report(pool: &PgPool, b: Binding) -> Uuid {
    let id = Uuid::new_v4();
    let payload = json!({"kind":"Espionage","resources":{"visibility":"Unknown"}});
    let report = orbit_engine::MissionReport {
        id: ReportId(id),
        event: orbit_engine::InputId(Uuid::new_v4()),
        kind: "Espionage".into(),
        at: 100,
        fleet: None,
        rules_hash: orbit_engine::Hash("0".repeat(64)),
        payloads: [(b.player, payload)].into(),
    };
    sqlx::query("INSERT INTO mission_reports(universe,id,event,kind,at_ms,data) VALUES($1,$2,$3,'Espionage',100,$4)")
        .bind(b.universe.0).bind(id).bind(report.event.0).bind(sqlx::types::Json(&report)).execute(pool).await.unwrap();
    sqlx::query(
        "INSERT INTO mission_report_recipients(report,recipient,created_revision) VALUES($1,$2,1)",
    )
    .bind(id)
    .bind(b.player.0)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("UPDATE mission_report_heads SET revision=1 WHERE recipient=$1")
        .bind(b.player.0)
        .execute(pool)
        .await
        .unwrap();
    id
}

#[tokio::test]
async fn issued_key_reads_only_its_empires_reports_and_metadata_until_revoked() {
    let (store, pool, u) = setup(20).await;
    let sessions = SessionService::new(store.clone());
    let signup = SignupPolicy {
        universe: u,
        max_players: 99,
    };
    let login = sessions
        .signup("key-owner", "test-password", signup, None)
        .await
        .unwrap();
    let other = sessions
        .signup("key-neighbor", "test-password", signup, None)
        .await
        .unwrap();
    let b = store
        .current_binding(login.session.account, u)
        .await
        .unwrap()
        .0;
    let neighbor = store
        .current_binding(other.session.account, u)
        .await
        .unwrap()
        .0;
    let report = spy_report(&pool, b).await;
    let private = spy_report(&pool, neighbor).await;
    let browser = Auth::Session(&login);
    let api = bot_http_router(store.clone());
    let disabled = orbit_transport_http::with_gameplay_mcp(
        api.clone(),
        store.clone(),
        "https://game.test",
        false,
    );
    let app =
        orbit_transport_http::with_gameplay_mcp(api, store.clone(), "https://game.test", true);

    let base = format!("/v1/universes/{u}");
    let collection = format!("{base}/api-keys");
    let without_csrf = Request::post(&collection)
        .header("content-type", "application/json")
        .header("origin", "https://game.test")
        .header("cookie", format!("orbit_session={}", login.token))
        .body(Body::from(r#"{"name":"unsigned"}"#))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(without_csrf).await.unwrap().status(),
        403
    );
    call(
        &app,
        browser,
        "POST",
        &collection,
        json!({"name":"reader","permissions":{"mode":"read_write"}}),
        400,
    )
    .await;
    let issued = call(
        &app,
        browser,
        "POST",
        &collection,
        json!({"name":" Observatory "}),
        201,
    )
    .await;
    let secret = issued["secret"].as_str().unwrap();
    let id = issued["key"]["id"]
        .as_str()
        .unwrap()
        .parse::<Uuid>()
        .unwrap();
    let item = format!("{collection}/{id}");
    let key = Auth::Key(secret);
    assert_eq!(issued["key"]["name"], "Observatory");
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT digest FROM player_api_keys WHERE id=$1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap(),
        token_digest(secret)
    );

    call(
        &app,
        key,
        "POST",
        &format!("{base}/chat/query"),
        json!({"context":context(b),"query":{"type":"Rooms"}}),
        200,
    )
    .await;
    call(&app, key, "POST", &format!("{base}/chat/commands"),
        json!({"context":context(b),"command_id":Uuid::new_v4(),"action":{"type":"Send","room":{"type":"Global"},"body":"hello"}}), 403).await;

    let renamed = call(
        &app,
        browser,
        "PATCH",
        &item,
        json!({"name":"Reports"}),
        200,
    )
    .await;
    assert_eq!(renamed["name"], "Reports");
    assert_eq!(renamed.as_object().unwrap().len(), 3);
    assert_eq!(
        call(&app, key, "GET", &collection, Value::Null, 200).await,
        json!([renamed])
    );
    assert_eq!(
        call(
            &app,
            Auth::Session(&other),
            "GET",
            &collection,
            Value::Null,
            200
        )
        .await,
        json!([])
    );
    call(
        &app,
        Auth::Session(&other),
        "DELETE",
        &item,
        Value::Null,
        404,
    )
    .await;
    for (method, path) in [("POST", &collection), ("PATCH", &item), ("DELETE", &item)] {
        call(&app, key, method, path, json!({"name":"unapproved"}), 403).await;
    }
    call(&app, key, "GET", "/v1/session", Value::Null, 403).await;
    let candidate = call(
        &app,
        key,
        "GET",
        &format!("{base}/binding?request_id={}", Uuid::new_v4()),
        Value::Null,
        200,
    )
    .await;
    assert_eq!(candidate["binding"], json!(b));
    call(
        &app,
        key,
        "GET",
        &format!("/v1/universes/{}/api-keys", Uuid::new_v4()),
        Value::Null,
        404,
    )
    .await;
    let reports = format!("{base}/reports");
    let query = json!({"context":context(b),"kind":"espionage","limit":20,"include_hidden":false});
    let page = call(&app, key, "POST", &reports, query.clone(), 200).await;
    assert!(
        page["data"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["id"] == json!(report))
    );
    let discover = json!({"jsonrpc":"2.0","id":1,"method":"tools/list"});
    let mcp_call = |name: &str, arguments: Value| json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":name,"arguments":arguments}});
    call(&disabled, key, "POST", "/mcp", discover.clone(), 404).await;
    call(&app, browser, "POST", "/mcp", discover.clone(), 401).await;
    let names = call(&app, key, "POST", "/mcp", discover.clone(), 200).await;
    assert!(
        names["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|tool| tool["name"] == "reports_list")
    );
    let read_reports = mcp_call("reports_list", json!({"kind":"esPioNage"}));
    let mcp_page = call(&app, key, "POST", "/mcp", read_reports.clone(), 200).await;
    assert_eq!(
        mcp_page["result"]["structuredContent"]["data"]["items"],
        page["data"]["items"]
    );
    let hidden = call(
        &app,
        key,
        "POST",
        "/mcp",
        mcp_call("reports_detail", json!({"report":private})),
        200,
    )
    .await;
    assert_eq!(hidden["result"]["structuredContent"]["status"], 404);
    let detail = call(
        &app,
        key,
        "POST",
        &format!("{reports}/{report}"),
        json!(context(b)),
        200,
    )
    .await;
    assert_eq!(detail["data"]["payload"]["kind"], "Espionage");
    call(
        &app,
        key,
        "POST",
        &format!("{reports}/{private}"),
        json!(context(b)),
        404,
    )
    .await;

    let mut config = store.universe_config(u).await.unwrap();
    let mut rules =
        player_permissions::PermissionRules::new(player_permissions::AccessMode::ReadWrite);
    rules.overrides.insert("reports.list".into(), false);
    config.policy.player_access.programmatic = Some(rules);
    store.apply_universe_config(&config).await.unwrap();
    call(&app, key, "POST", &reports, query, 403).await;
    let denied = call(&app, key, "POST", "/mcp", read_reports, 200).await;
    assert_eq!(denied["result"]["structuredContent"]["status"], 403);
    let names = call(&app, key, "POST", "/mcp", discover.clone(), 200).await;
    assert!(
        names["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .all(|tool| tool["name"] != "reports_list")
    );
    let probe = json!({
        "protocol": 4, "binding": b, "command_id": Uuid::new_v4(),
        "command": {
            "type": "World",
            "action": {
                "type": "LaunchFleet",
                "expected_terms_hash": "0".repeat(64),
                "intent": {
                    "mission": "Espionage",
                    "origin": Uuid::new_v4(),
                    "destination": {
                        "type": "Body", "id": Uuid::new_v4(),
                        "expected_kind": "Planet", "expected_owner": neighbor.player
                    },
                    "ships": [{"owner": b.player, "ship_type": "EspionageProbe", "count": "1"}],
                    "cargo": {"metal": "0", "crystal": "0", "deuterium": "0"},
                    "speed_percent": 100
                }
            }
        }
    });
    let denial = call(
        &app,
        key,
        "POST",
        &format!("{base}/machine/commands"),
        probe,
        403,
    )
    .await;
    assert_eq!(denial["code"], "Forbidden");
    let mut config = store.universe_config(u).await.unwrap();
    config.policy.player_access.programmatic = Some(player_permissions::PermissionRules::new(
        player_permissions::AccessMode::Disabled,
    ));
    store.apply_universe_config(&config).await.unwrap();
    call(&app, key, "POST", "/mcp", discover.clone(), 403).await;
    call(&app, key, "GET", &collection, Value::Null, 403).await;
    call(&app, browser, "DELETE", &item, Value::Null, 204).await;
    call(&app, key, "GET", &collection, Value::Null, 401).await;
    call(&app, key, "POST", "/mcp", discover, 401).await;
    assert_eq!(
        call(&app, browser, "GET", &collection, Value::Null, 200).await,
        json!([])
    );
}

#[tokio::test]
async fn concurrent_issuance_respects_the_cap_and_rebinding_revokes_old_keys() {
    let (store, pool, u) = setup(20).await;
    let login = SessionService::new(store.clone())
        .signup(
            "key-rotation",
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
        .current_binding(login.session.account, u)
        .await
        .unwrap()
        .0;
    let owner = principal(b);
    for _ in 1..MAX_PLAYER_KEYS {
        issue_player_key(&store, owner, "Reader").await.unwrap();
    }
    let (one, two) = tokio::join!(
        issue_player_key(&store, owner, "One"),
        issue_player_key(&store, owner, "Two")
    );
    let last = match (one, two) {
        (Ok(key), Err(ServiceError::Conflict)) | (Err(ServiceError::Conflict), Ok(key)) => key,
        _ => panic!("exactly one remaining slot must be issued"),
    };
    let digest = token_digest(&last.secret);
    assert!(
        store
            .authenticate_player_key(&digest)
            .await
            .unwrap()
            .is_some()
    );
    // Replacing an empire is an in-place membership update during a reset.
    let successor = Uuid::new_v4();
    sqlx::query("INSERT INTO players(id,universe) VALUES($1,$2)")
        .bind(successor)
        .bind(u.0)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE universe_memberships SET player=$1 WHERE universe=$2 AND account=$3")
        .bind(successor)
        .bind(u.0)
        .bind(b.account.0)
        .execute(&pool)
        .await
        .unwrap();
    assert!(
        store
            .authenticate_player_key(&digest)
            .await
            .unwrap()
            .is_none()
    );
    assert!(store.list_player_keys(owner).await.unwrap().is_empty());
}
