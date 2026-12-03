use super::*;
use serde_json::json;

async fn stream(app: &Router, f: &Fixture, after: Option<&str>, live_chat: bool) -> Body {
    let b = f.bindings[1];
    let mut request = Request::get(format!(
        "/v1/universes/{}/updates?epoch={}",
        b.universe, b.epoch
    ))
    .header("cookie", format!("orbit_session={}", f.sessions[1].token));
    if live_chat {
        request = request.header("x-orbit-live-chat", "1");
    }
    if let Some(cursor) = after {
        request = request.header("last-event-id", cursor);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    response.into_body()
}

async fn next_event(body: &mut Body) -> GameUpdate {
    let bytes = body
        .frame()
        .await
        .expect("SSE stream closed")
        .unwrap()
        .into_data()
        .unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(text.lines().any(|l| l == "event: game-update"));
    let data = text
        .lines()
        .find_map(|l| l.strip_prefix("data: "))
        .expect("game-update data");
    let update: GameUpdate = serde_json::from_str(data).unwrap();
    assert_eq!(
        text.lines().find_map(|l| l.strip_prefix("id: ")),
        update.cursor.as_deref()
    );
    update
}

#[tokio::test]
async fn another_player_receives_committed_chat_live_and_after_resuming_their_cursor() {
    let f = Fixture::new().await;
    let app = orbit_transport_http::router(
        f.store.clone(),
        orbit_transport_http::HttpConfig {
            account_url: None,
            signup: None,
            signup_per_minute: 5,
            legacy_signup_enabled: false,
            origin: "https://game.test".into(),
            assets: "missing".into(),
            login_per_minute: 30,
            wake: None,
            observer: None,
        },
    );
    let b = f.bindings[1];
    let mut ready = f.store.watch_updates(b).unwrap();
    let (stop, drain) = tokio::sync::watch::channel(false);
    let store = f.store.clone();
    let listener = tokio::spawn(async move {
        store.listen_updates(drain).await;
    });
    // The listener wakes subscribers after successfully issuing LISTEN.
    ready.changed().await;
    drop(ready);

    let mut live = stream(&app, &f, None, true).await;
    let start = next_event(&mut live).await;
    assert!(matches!(start.event, StreamEvent::Reset));
    let command_id = command_id_at(1000);
    let sender = f.bindings[0];
    let action = json!({
        "context": { "binding": sender, "request_id": Uuid::new_v4() },
        "command_id":command_id,
        "action":{"type":"Send","room":{"type":"Direct","player":b.player},"body":"Debris at [1:2:3]"}
    });
    let url = format!("/v1/universes/{}/chat/commands", b.universe);
    let send = || {
        http(
            &app,
            &url,
            Some(action.clone()),
            Some(&f.sessions[0]),
            Some("https://game.test"),
            true,
        )
    };
    let (status, receipt) = send().await;
    assert_eq!(status, StatusCode::OK, "{receipt}");
    assert_eq!(receipt["command_id"], command_id.to_string());
    let committed = next_event(&mut live).await;
    assert!(matches!(committed.event, StreamEvent::ChatChanged));
    assert_eq!(committed.binding, b);
    drop(live);
    // Replaying the same send after a lost response retains just one message.
    assert_eq!(send().await, (StatusCode::OK, receipt));
    let mut resumed = stream(&app, &f, start.cursor.as_deref(), true).await;
    let replay = next_event(&mut resumed).await;
    assert_eq!(replay.cursor, committed.cursor);
    assert!(matches!(replay.event, StreamEvent::ChatChanged));
    drop(resumed);
    let mut legacy = stream(&app, &f, start.cursor.as_deref(), false).await;
    let compatible = next_event(&mut legacy).await;
    assert_eq!(compatible.cursor, committed.cursor);
    assert!(
        matches!(compatible.event, StreamEvent::Invalidate { minimum_viewer_revision } if minimum_viewer_revision == "0")
    );
    drop(legacy);

    let (status, result) = http(&app, &format!("/v1/universes/{}/chat/query", b.universe),
        Some(json!({"context":{"binding":b,"request_id":Uuid::new_v4()},"query":{"type":"History","room":{"type":"Direct","player":sender.player}}})),
        Some(&f.sessions[1]), Some("https://game.test"), true).await;
    assert_eq!(status, StatusCode::OK, "{result}");
    let history: ChatView = serde_json::from_value(result).unwrap();
    assert_eq!(history.binding, b);
    assert_eq!(history.messages.len(), 1);
    assert_eq!(history.messages[0].body, "Debris at [1:2:3]");
    assert_eq!(history.messages[0].sender, sender.player);

    stop.send(true).unwrap();
    listener.await.unwrap();
}
