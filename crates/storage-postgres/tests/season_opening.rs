use orbit_application::*;
use orbit_storage_postgres::PgStore;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

const OPEN: i64 = 4_000_000_000_000;
const DAWN: i64 = OPEN + 1000;

async fn human(db: &PgStore, u: UniverseId, name: &str) -> Binding {
    let result = SessionService::new(db.clone())
        .signup(
            name,
            "fixture-password",
            SignupPolicy {
                universe: u,
                max_players: 100,
            },
            None,
        )
        .await
        .unwrap();
    db.current_binding(result.session.account, u)
        .await
        .unwrap()
        .0
}
async fn mail(db: &PgStore, from: Binding, to: PlayerId, text: &str) -> Uuid {
    db.social_command(SocialCommandRequest {
        context: QueryContext {
            binding: from,
            request_id: Uuid::new_v4(),
        },
        command_id: command_id_at(1000),
        action: SocialAction::Send {
            player: to,
            body: text.into(),
        },
    })
    .await
    .unwrap()
    .message
    .unwrap()
}

async fn radio_count(pool: &PgPool, u: Uuid) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM chat_messages WHERE universe=$1 AND room='global'")
        .bind(u)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn deployment_is_dark_and_restarted_reveal_and_character_pass_send_once() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let db = PgStore::connect(&url).await.unwrap();
    let pool = PgPool::connect(&url).await.unwrap();
    db.migrate().await.unwrap();
    db.set_test_time(1000).await.unwrap();
    let u = UniverseId(Uuid::new_v4());
    db.create_universe(&UniverseCreate {
        universe: u,
        immutable: Default::default(),
        policy: Default::default(),
    })
    .await
    .unwrap();
    let a = human(&db, u, "scout").await;
    let b = human(&db, u, "witness").await;
    let e = a.epoch.0;
    assert!(
        db.opening_tern(u.0, e).await.is_err(),
        "another production universe must refuse activation"
    );
    sqlx::query("UPDATE universes SET development=true WHERE id=$1")
        .bind(u.0)
        .execute(&pool)
        .await
        .unwrap();
    assert!(db.pending_openings().await.unwrap().is_empty());
    db.opening_tick(u.0, e).await.unwrap();
    let inactive = db.opening_status(a, true).await.unwrap();
    assert_eq!(
        inactive,
        OpeningStatus {
            beat: None,
            discovery: None
        }
    );
    assert!(db.opening_tern(u.0, Uuid::new_v4()).await.is_err());
    db.opening_tern(u.0, e).await.unwrap();
    db.opening_tern(u.0, e).await.unwrap();
    let state = db.opening_inspect(u.0).await.unwrap();
    let tern = PlayerId(serde_json::from_value(state["actors"]["tern"].clone()).unwrap());
    assert_eq!(state["schedule"], Value::Null);
    db.opening_schedule(u.0, e, "signal", OPEN, Some(DAWN))
        .await
        .unwrap();
    db.opening_rehearse(u.0, e, OPEN - 1).await.unwrap();
    assert_eq!(db.opening_status(a, true).await.unwrap(), inactive);
    db.opening_rehearse(u.0, e, OPEN).await.unwrap();
    assert_eq!(db.opening_status(a, false).await.unwrap().discovery, None);
    let (one, two) = tokio::join!(db.opening_status(a, true), db.opening_status(b, true));
    let result = one.unwrap();
    assert_eq!(result, two.unwrap());
    assert!(
        matches!(result.discovery.as_ref().unwrap().player,Some(p) if p==a.player || p==b.player)
    );
    drop(db);
    let db = PgStore::connect(&url).await.unwrap();
    db.opening_rehearse(u.0, e, DAWN + 86400000).await.unwrap();
    let (one, two) = tokio::join!(db.opening_tick(u.0, e), db.opening_tick(u.0, e));
    one.unwrap();
    two.unwrap();
    assert_eq!(db.opening_status(a, false).await.unwrap(), result);
    assert_eq!(result.beat.as_deref(), Some("signal"));
    assert_eq!(radio_count(&pool, u.0).await, 1);
    assert_eq!(db.pending_openings().await.unwrap(), Vec::new());
    assert!(
        db.opening_schedule(u.0, e, "salvage", DAWN, None)
            .await
            .is_err()
    );

    let key = token_digest("s001_fixture_a");
    db.opening_key(u.0, e, "tern", Some(&key)).await.unwrap();
    let id = mail(&db, a, tern, "What did you see?").await;
    let unrelated = mail(&db, a, b.player, "private").await;
    let inbox = db.opening_mail(u, &key, OpeningMail::Inbox).await.unwrap();
    assert_eq!(inbox["messages"].as_array().unwrap().len(), 1);
    assert_eq!(inbox["messages"][0]["id"], id.to_string());
    let read = |id| OpeningMail::Read {
        channel: "mail".into(),
        inbound: id,
    };
    assert!(db.opening_mail(u, &key, read(unrelated)).await.is_err());
    assert!(db.opening_mail(u, "bad", read(id)).await.is_err());
    let reply = || OpeningMail::Reply {
        channel: "mail".into(),
        inbound: id,
        body: "Two flashes.".into(),
    };
    let (one, two) = tokio::join!(
        db.opening_mail(u, &key, reply()),
        db.opening_mail(u, &key, reply())
    );
    assert_eq!(one.unwrap(), two.unwrap());
    let restarted = PgStore::connect(&url).await.unwrap();
    let receipt = restarted.opening_mail(u, &key, reply()).await.unwrap();
    let thread = restarted.opening_mail(u, &key, read(id)).await.unwrap();
    assert_eq!(thread["reply_command"], receipt["command_id"]);
    assert_eq!(thread["recent_newest_first"].as_array().unwrap().len(), 2);
    assert!(
        restarted
            .opening_mail(u, &key, OpeningMail::Inbox)
            .await
            .unwrap()["messages"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    db.social_command(SocialCommandRequest {
        context: QueryContext {
            binding: a,
            request_id: Uuid::new_v4(),
        },
        command_id: command_id_at(1000),
        action: SocialAction::Block { player: tern },
    })
    .await
    .unwrap();
    assert!(db.opening_mail(u, &key, read(id)).await.is_err());
    db.opening_schedule(u.0, e, "vigil", DAWN + 1, None)
        .await
        .unwrap();
    assert_eq!(
        db.opening_status(a, false).await.unwrap().beat.as_deref(),
        Some("vigil")
    );
    db.opening_schedule(u.0, e, "salvage", DAWN + 2, None)
        .await
        .unwrap();
    assert_eq!(
        db.opening_status(a, false).await.unwrap().beat.as_deref(),
        Some("salvage")
    );
    sqlx::query("UPDATE universes SET epoch=gen_random_uuid() WHERE id=$1")
        .bind(u.0)
        .execute(&pool)
        .await
        .unwrap();
    assert!(db.opening_status(a, true).await.is_err());
    assert!(db.opening_mail(u, &key, OpeningMail::Inbox).await.is_err());
    assert_eq!(
        db.opening_inspect(u.0).await.unwrap()["status"]["beat"],
        Value::Null
    );
}

#[tokio::test]
async fn dawn_observation_survives_delivery_failure_and_scoped_http_replies_stay_in_their_rooms() {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use serde_json::json;
    use tower::ServiceExt;
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let db = PgStore::connect(&url).await.unwrap();
    db.migrate().await.unwrap();
    db.set_test_time(1000).await.unwrap();
    let pool = PgPool::connect(&url).await.unwrap();
    let u = UniverseId(Uuid::new_v4());
    db.create_universe(&UniverseCreate {
        universe: u,
        immutable: Default::default(),
        policy: Default::default(),
    })
    .await
    .unwrap();
    sqlx::query("UPDATE universes SET development=true WHERE id=$1")
        .bind(u.0)
        .execute(&pool)
        .await
        .unwrap();
    let actor = human(&db, u, "survey-fixture").await;
    let scout = human(&db, u, "radio-scout").await;
    let e = actor.epoch.0;
    sqlx::query(
        "INSERT INTO s001_opening_actors(universe,epoch,role,player) VALUES($1,$2,'tern',$3)",
    )
    .bind(u.0)
    .bind(e)
    .bind(actor.player.0)
    .execute(&pool)
    .await
    .unwrap();
    db.opening_schedule(u.0, e, "signal", OPEN, Some(DAWN))
        .await
        .unwrap();
    db.opening_rehearse(u.0, e, DAWN + 1).await.unwrap();
    db.set_global_chat_enabled(u, false).await.unwrap();
    assert!(db.opening_tick(u.0, e).await.is_err());
    let discovery = db
        .opening_status(scout, true)
        .await
        .unwrap()
        .discovery
        .unwrap();
    assert_eq!((discovery.player, discovery.at_ms), (None, DAWN));
    assert_eq!(radio_count(&pool, u.0).await, 0);
    db.set_global_chat_enabled(u, true).await.unwrap();
    let restarted = PgStore::connect(&url).await.unwrap();
    restarted.opening_tick(u.0, e).await.unwrap();
    assert_eq!(radio_count(&pool, u.0).await, 1);

    let key = format!("s001_{}", "ab".repeat(32));
    db.opening_key(u.0, e, "tern", Some(&token_digest(&key)))
        .await
        .unwrap();
    let app = orbit_transport_http::router(
        db.clone(),
        orbit_transport_http::HttpConfig {
            origin: "https://game.test".into(),
            assets: "missing".into(),
            account_url: None,
            signup: None,
            signup_per_minute: 5,
            legacy_signup_enabled: false,
            login_per_minute: 30,
            wake: None,
            observer: None,
        },
    );
    let post = |path: &str, body: Value, key: &str| {
        let app = app.clone();
        let request = Request::post(format!("/v1/universes/{u}/opening/{path}"))
            .header("authorization", format!("Bearer {key}"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        async move {
            let response = app.oneshot(request).await.unwrap();
            let status = response.status();
            let value: Value =
                serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                    .unwrap();
            (status, value)
        }
    };
    let inbox = json!({"action":"inbox"});
    assert_ne!(
        post("character", inbox.clone(), "wrong").await.0,
        StatusCode::OK
    );
    assert_ne!(
        post(
            "discover",
            json!({"binding":scout,"request_id":Uuid::new_v4()}),
            &key
        )
        .await
        .0,
        StatusCode::OK
    );
    for (room, text) in [
        (ChatRoom::Global, "Unaddressed"),
        (ChatRoom::Global, "Tern, do you copy?"),
        (
            ChatRoom::Direct {
                player: actor.player,
            },
            "Private radio check",
        ),
    ] {
        db.chat_command(ChatCommandRequest {
            context: QueryContext {
                binding: scout,
                request_id: Uuid::new_v4(),
            },
            command_id: command_id_at(1000),
            action: ChatAction::Send {
                room,
                body: text.into(),
            },
        })
        .await
        .unwrap();
    }
    let (ok, view) = post("character", inbox.clone(), &key).await;
    assert_eq!(ok, StatusCode::OK);
    let messages = view["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    for msg in messages {
        let action = json!({"action":"reply","channel":msg["channel"],"inbound":msg["id"],"body":"We copy."});
        assert_eq!(post("character", action, &key).await.0, StatusCode::OK);
    }
    for room in [
        ChatRoom::Global,
        ChatRoom::Direct {
            player: actor.player,
        },
    ] {
        let view = db
            .chat_query(ChatQueryRequest {
                context: QueryContext {
                    binding: scout,
                    request_id: Uuid::new_v4(),
                },
                query: ChatQuery::History { room },
            })
            .await
            .unwrap();
        assert_eq!(
            view.messages
                .iter()
                .filter(|m| m.sender == actor.player && m.body == "We copy.")
                .count(),
            1
        );
    }
    assert!(
        post("character", inbox, &key).await.1["messages"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}
