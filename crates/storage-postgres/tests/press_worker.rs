//! Lease loss before a provider tool response is acknowledged must not duplicate
//! work; the losing worker must lose its write authority. Use make test-db DB_SUITES=press_worker.
#![cfg(feature = "test-support")]
use orbit_application::{StoreError, UniverseId};
use orbit_storage_postgres::PgStore;
use orbit_storage_postgres::press_worker::{DAY_MS, NOON_MS};
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
async fn lease_takeover_replays_the_saved_call_and_fences_its_predecessor() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url)
        .await
        .unwrap()
        .with_newspaper_enabled(true);
    store.migrate().await.unwrap();
    let u = UniverseId(Uuid::new_v4());
    store
        .seed(
            u,
            0,
            10,
            &["press-password-one".into(), "press-password-two".into()],
        )
        .await
        .unwrap();
    let at = DAY_MS + 3_600_000;
    store.press_schedule(u, at).await.unwrap();
    let initial = store.press_claim(u, at).await.unwrap().unwrap();
    assert_eq!(initial.byline, "M. Vell");
    let a = json!({"brief":"Look into salvage.","assignments":{"salvage":"Find the field.","diplomacy":"Ask an alliance.","community":"Talk to a new empire."}});
    let pending = json!([{"type":"function_call","call_id":"call-A","name":"set_brief","arguments":a.to_string()}]);
    let history = json!([{"press_at":at,"handoff":{"assignment":"editorial meeting"}}]);
    store
        .press_checkpoint(initial.token, &history, Some(&pending), false)
        .await
        .unwrap();
    let receipt = store
        .press_worker_tool(&initial, "call-A", "set_brief", &a, at)
        .await
        .unwrap();
    let db = sqlx::PgPool::connect(&url).await.unwrap();
    sqlx::query(
        "UPDATE press_turns SET lease_until=clock_timestamp()-interval '1 second' WHERE id=$1",
    )
    .bind(initial.id)
    .execute(&db)
    .await
    .unwrap();
    let next = store.press_claim(u, at).await.unwrap().unwrap();
    assert_eq!(next.id, initial.id);
    assert_ne!(next.token, initial.token);
    assert_eq!(next.pending, Some(pending));
    assert_eq!(next.history, history);
    assert!(matches!(
        store
            .press_worker_tool(&initial, "call-A", "set_brief", &a, at)
            .await,
        Err(StoreError::StaleClaim)
    ));
    assert_eq!(
        receipt,
        store
            .press_worker_tool(&next, "call-A", "set_brief", &a, at)
            .await
            .unwrap()
    );
    store
        .press_checkpoint(next.token, &history, None, true)
        .await
        .unwrap();
    let writer = store.press_claim(u, at).await.unwrap().unwrap();
    assert_eq!(writer.history, json!([]));
    assert!(matches!(
        store
            .press_worker_tool(&writer, "denied", "dismiss_staff", &json!({}), at)
            .await,
        Err(StoreError::Conflict)
    ));
    // An answered interview wakes one reporter; its deadline cannot file another
    // story. A subsequent genuine answer has a distinct cause.
    let story = store
        .press_worker_tool(
            &writer,
            "open",
            "open_story",
            &json!({"title":"Fuel bill","handoff":"Ask the pilot"}),
            at,
        )
        .await
        .unwrap();
    let player: Uuid =
        sqlx::query_scalar("SELECT player FROM universe_memberships WHERE universe=$1 LIMIT 1")
            .bind(u.0)
            .fetch_one(&db)
            .await
            .unwrap();
    let interview = store
        .press_worker_tool(
            &writer,
            "ask",
            "request_comment",
            &json!({"story":story,"player":player,"question":"Who paid for fuel?"}),
            at,
        )
        .await
        .unwrap();
    store
        .press_worker_tool(
            &writer,
            "wait",
            "await_comment",
            &json!({"interview":interview}),
            at,
        )
        .await
        .unwrap();
    for second in [1_i64, 2] {
        sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES(gen_random_uuid(),$1,$2,'Reply',$3,$4)")
            .bind(u.0).bind(writer.epoch).bind(at+second).bind(json!({"interview":interview,"body":"I paid.","player":player}))
            .execute(&db).await.unwrap();
        store.press_schedule(u, at + second).await.unwrap();
    }
    let (wake,cancelled):(i64,i64)=sqlx::query_as("SELECT count(*) FILTER(WHERE cause LIKE 'reply:%'), count(*) FILTER(WHERE cause LIKE 'filing:%' AND finished)
        FROM press_turns WHERE production=$1").bind(writer.production).fetch_one(&db).await.unwrap();
    assert_eq!((wake, cancelled), (2, 1));
    let future = Uuid::new_v4();
    for id in [future, Uuid::new_v4()] {
        sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES($1,$2,$3,'Dispute',$4,$5)")
            .bind(id).bind(u.0).bind(writer.epoch).bind(at+2000).bind(json!({"body":"It was our bill."})).execute(&db).await.unwrap();
    }
    assert_eq!(
        store
            .press_worker_tool(
                &writer,
                "search",
                "search_newsroom",
                &json!({"kind":"Dispute"}),
                at
            )
            .await
            .unwrap(),
        json!([])
    );
    assert!(matches!(
        store
            .press_worker_tool(
                &writer,
                "future",
                "read_record",
                &json!({"kind":"Dispute","id":future}),
                at
            )
            .await,
        Err(StoreError::NotFound)
    ));
    store.press_schedule(u, at + 2000).await.unwrap();
    let wakes: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM press_turns WHERE production=$1 AND cause LIKE 'Dispute:%'",
    )
    .bind(writer.production)
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(wakes, 1);
    assert!(!store.press_emergency_print(u, at).await.unwrap());
    let noon = DAY_MS + NOON_MS;
    let (a, b) = tokio::join!(
        store.press_emergency_print(u, noon),
        store.press_emergency_print(u, noon)
    );
    assert_ne!(a.unwrap(), b.unwrap());
    let figures:i64=sqlx::query_scalar("SELECT jsonb_array_length(edition->'figures')::bigint FROM press_editions WHERE universe=$1")
        .bind(u.0).fetch_one(&db).await.unwrap();
    assert_eq!(figures, 4);
    assert!(matches!(
        store
            .press_worker_tool(
                &writer,
                "late",
                "open_story",
                &json!({"title":"Late","handoff":"Already printed"}),
                noon
            )
            .await,
        Err(StoreError::StaleClaim)
    ));
    // Two malformed terminal calls may close a desk, never the whole production.
    let tomorrow = noon + DAY_MS;
    store.press_schedule(u, tomorrow - 1_000).await.unwrap();
    let meeting = store
        .press_claim_for(u, tomorrow - 1_000, Some(tomorrow))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(meeting.purpose, "brief");
    store
        .press_finish_unfiled(
            &meeting,
            &json!([{"press_at":tomorrow-1_000}]),
            tomorrow - 1_000,
        )
        .await
        .unwrap();
    for _ in 0..3 {
        let reporter = store
            .press_claim_for(u, tomorrow - 1_000, Some(tomorrow))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(reporter.purpose, "report");
        store
            .press_finish_unfiled(&reporter, &json!([]), tomorrow - 1_000)
            .await
            .unwrap();
    }
    store.press_schedule(u, tomorrow).await.unwrap();
    // Late replies from an earlier edition also get a chance to file.
    loop {
        let turn = store
            .press_claim_for(u, tomorrow, Some(tomorrow))
            .await
            .unwrap()
            .unwrap();
        let editorial = turn.purpose == "edit";
        store
            .press_finish_unfiled(&turn, &json!([]), tomorrow)
            .await
            .unwrap();
        store.press_schedule(u, tomorrow).await.unwrap();
        if editorial {
            break;
        }
    }
    let publisher = store
        .press_claim_for(u, tomorrow, Some(tomorrow))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(publisher.purpose, "publish");
    store.press_print(&publisher, tomorrow).await.unwrap();
    assert!(store.press_printed_today(u, tomorrow).await.unwrap());
    let figure_count:i32=sqlx::query_scalar("SELECT jsonb_array_length(edition->'figures') FROM press_editions WHERE universe=$1 AND closes_at=$2")
        .bind(u.0).bind(tomorrow).fetch_one(&db).await.unwrap();
    assert_eq!(figure_count, 8);
}
