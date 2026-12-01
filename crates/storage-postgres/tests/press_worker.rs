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
        if reporter.desk == "community" {
            let unapproved = json!({"section":"Community","headline":"Unreviewed filing","body":"A draft awaiting an editor."});
            store
                .press_worker_tool(
                    &reporter,
                    "file",
                    "file_story",
                    &unapproved,
                    tomorrow - 1_000,
                )
                .await
                .unwrap();
            store
                .press_checkpoint(reporter.token, &json!([]), None, true)
                .await
                .unwrap();
        } else {
            store
                .press_finish_unfiled(&reporter, &json!([]), tomorrow - 1_000)
                .await
                .unwrap();
        }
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
    let selection: Vec<Uuid> =
        sqlx::query_scalar("SELECT selection FROM press_production WHERE id=$1")
            .bind(publisher.production)
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(
        selection.is_empty(),
        "failed review must not approve unreviewed filings"
    );
    store.press_print(&publisher, tomorrow).await.unwrap();
    assert!(store.press_printed_today(u, tomorrow).await.unwrap());
    let figure_count:i32=sqlx::query_scalar("SELECT jsonb_array_length(edition->'figures') FROM press_editions WHERE universe=$1 AND closes_at=$2")
        .bind(u.0).bind(tomorrow).fetch_one(&db).await.unwrap();
    assert_eq!(figure_count, 8);
}

#[tokio::test]
async fn short_layout_commissions_missing_beats_once_and_fills_verified_gaps() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url)
        .await
        .unwrap()
        .with_newspaper_enabled(true);
    let db = sqlx::PgPool::connect(&url).await.unwrap();
    store.migrate().await.unwrap();
    let u = UniverseId(Uuid::new_v4());
    let accounts = std::array::from_fn(|i| orbit_storage_postgres::MvpAccount {
        name: format!("breadth-{u}-{i}"),
        password: Uuid::new_v4().to_string(),
    });
    store
        .bootstrap_mvp_fleets(u, 0, &accounts, &[71; 32])
        .await
        .unwrap();
    let noon = DAY_MS + NOON_MS;
    store.press_schedule(u, noon).await.unwrap();
    let meeting = store.press_claim(u, noon).await.unwrap().unwrap();
    store.press_worker_tool(&meeting,"assign","set_brief",&json!({"brief":"Cover all three beats.","assignments":{"community":"Find a classified.","diplomacy":"Ask an alliance.","salvage":"Cover the field."}}),noon).await.unwrap();
    store
        .press_checkpoint(meeting.token, &json!([]), None, true)
        .await
        .unwrap();
    let mut accepted = Vec::new();
    let reply_id = Uuid::new_v4();
    let sighting: Uuid = sqlx::query_scalar(
        "INSERT INTO press_observations(universe,epoch,source_key,kind,source,observed_at,recorded_at,facts)
         VALUES ($1,$2,'sighting','first_ship','Shipyard',$3,$3,$4) RETURNING id",
    ).bind(u.0).bind(meeting.epoch).bind(noon).bind(json!({"ship":"Cruiser","game_at":noon-90000})).fetch_one(&db).await.unwrap();
    let named_source: Uuid =
        sqlx::query_scalar("SELECT player FROM universe_memberships WHERE universe=$1 LIMIT 1")
            .bind(u.0)
            .fetch_one(&db)
            .await
            .unwrap();
    sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES($1,$2,$3,'Reply',$4,$5)")
        .bind(reply_id).bind(u.0).bind(meeting.epoch).bind(noon)
        .bind(json!({"player":named_source,"body":"Bring your own ships."})).execute(&db).await.unwrap();
    for _ in 0..3 {
        let writer = store.press_claim(u, noon).await.unwrap().unwrap();
        if writer.desk == "community" {
            let mut copy = json!({"section":"Community","headline":"A moonshot on credit",
                "body":"The advertiser says “Bring your own ships.”","sources":[{"kind":"Reply","id":reply_id},{"kind":"Observation","id":sighting}],
                "quotes":[{"reply":reply_id,"text":"Bring your own ships."}]});
            copy["image"] = json!({"src":"https://example.invalid/secret.png","alt":"ship","caption":"Docked."});
            assert!(
                matches!(store.press_worker_tool(&writer,"bad-photo","file_story",&copy,noon).await,
                Err(StoreError::PressFiling(msg)) if msg.contains("image.src"))
            );
            copy.as_object_mut().unwrap().remove("image");
            let receipt = store
                .press_worker_tool(&writer, "file", "file_story", &copy, noon)
                .await
                .unwrap();
            accepted.push(receipt["filed"].clone());
            assert!(matches!(
                store
                    .press_worker_tool(
                        &writer,
                        "writer-edit",
                        "edit_copy",
                        &json!({"id":receipt["filed"],"revision":1,"body":"New body."}),
                        noon
                    )
                    .await,
                Err(StoreError::Conflict)
            ));
            store
                .press_checkpoint(writer.token, &json!([]), None, true)
                .await
                .unwrap();
        } else {
            store
                .press_finish_unfiled(&writer, &json!([]), noon)
                .await
                .unwrap();
        }
    }
    store.press_schedule(u, noon).await.unwrap();
    let first_edit = store.press_claim(u, noon).await.unwrap().unwrap();
    assert_eq!(first_edit.purpose, "edit");
    let list = store
        .press_worker_tool(&first_edit, "read-copy", "list_copy", &json!({}), noon)
        .await
        .unwrap();
    assert_eq!(list[0]["revision"], 1);
    assert_eq!(list[0]["observations"].as_array().unwrap().len(), 1);
    assert_eq!(list[0]["observations"][0]["id"], json!(sighting));
    assert_eq!(
        list[0]["observations"][0]["game_at_utc"],
        "1970-01-02 11:58:30"
    );
    assert_eq!(list[0]["observations"][0]["facts"]["ship"], "Cruiser");
    let filed = &accepted[0];
    let original = &list[0]["article"];
    let invalid = json!({"id":filed,"revision":1,"body":"They said “Free ships for everyone.”"});
    assert!(
        matches!(store.press_worker_tool(&first_edit,"bad-quote","edit_copy",&invalid,noon).await,
        Err(StoreError::PressFiling(msg)) if msg.contains("quoted passage"))
    );
    let invalid = json!({"id":filed,"revision":1,"body":"Launch timestamp: 1796009788258."});
    assert!(matches!(
        store
            .press_worker_tool(&first_edit, "raw-clock", "edit_copy", &invalid, noon)
            .await,
        Err(StoreError::PressFiling(_))
    ));
    let patch = json!({"id":filed,"revision":1,"headline":"A free shot costs a fleet","dek":"The customer supplies the ships."});
    let edited = store
        .press_worker_tool(&first_edit, "first-polish", "edit_copy", &patch, noon)
        .await
        .unwrap();
    assert_eq!(edited, json!({"id":filed,"revision":2}));
    assert_eq!(
        store
            .press_worker_tool(&first_edit, "first-polish", "edit_copy", &patch, noon)
            .await
            .unwrap(),
        edited
    );
    assert!(
        matches!(store.press_worker_tool(&first_edit,"stale-polish","edit_copy",&patch,noon).await,
        Err(StoreError::PressFiling(msg)) if msg.contains("current revision"))
    );
    let proof = store
        .press_worker_tool(&first_edit, "read-proof", "list_copy", &json!({}), noon)
        .await
        .unwrap();
    assert_eq!(proof[0]["article"]["quotes"], original["quotes"]);
    assert_eq!(proof[0]["article"]["body"], original["body"]);
    let patch = json!({"id":filed,"revision":2,"body":"One free moonshot. Bring a fleet."});
    assert_eq!(
        store
            .press_worker_tool(&first_edit, "cut-last-paragraph", "edit_copy", &patch, noon)
            .await
            .unwrap()["revision"],
        3
    );
    let (baseline, changed, revision): (serde_json::Value, serde_json::Value, i32) =
        sqlx::query_as("SELECT original_copy,copy,revision FROM press_filed_copy WHERE id=$1")
            .bind(Uuid::parse_str(filed.as_str().unwrap()).unwrap())
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(baseline, *original);
    assert_eq!(revision, 3);
    assert_eq!(changed["sources"], original["sources"]);
    assert_eq!(changed["quotes"], json!([]));
    let selection = json!({"articles":accepted});
    let receipt = store
        .press_worker_tool(
            &first_edit,
            "choose",
            "select_for_edition",
            &selection,
            noon,
        )
        .await
        .unwrap();
    assert_eq!(receipt["recommissioned"], true);
    assert_eq!(
        receipt,
        store
            .press_worker_tool(
                &first_edit,
                "choose",
                "select_for_edition",
                &selection,
                noon
            )
            .await
            .unwrap()
    );
    store
        .press_checkpoint(first_edit.token, &json!([]), None, true)
        .await
        .unwrap();
    let mut desks = Vec::new();
    for _ in 0..2 {
        let writer = store.press_claim(u, noon).await.unwrap().unwrap();
        assert_eq!(writer.purpose, "followup");
        assert!(writer.assignment.contains("A free shot costs a fleet"));
        desks.push(writer.desk.clone());
        store
            .press_finish_unfiled(&writer, &json!([]), noon)
            .await
            .unwrap();
    }
    desks.sort();
    assert_eq!(desks, ["diplomacy", "salvage"]);
    let final_edit = store.press_claim(u, noon).await.unwrap().unwrap();
    let result = store
        .press_worker_tool(&final_edit, "final", "select_for_edition", &selection, noon)
        .await
        .unwrap();
    assert_eq!(result["selected"], selection["articles"]);
    store
        .press_checkpoint(final_edit.token, &json!([]), None, true)
        .await
        .unwrap();
    for (kind, facts) in [
        (
            "player_totals",
            json!({"players":2,"total_displayed_points":"500"}),
        ),
        ("planet_totals", json!({"planets":4})),
    ] {
        sqlx::query("INSERT INTO press_observations(universe,epoch,source_key,kind,source,observed_at,recorded_at,facts) VALUES($1,$2,$3,$3,'Public feed',$4,$4,$5)")
            .bind(u.0).bind(meeting.epoch).bind(kind).bind(noon-1000).bind(facts).execute(&db).await.unwrap();
    }
    store.press_schedule(u, noon).await.unwrap();
    let publish = store.press_claim(u, noon).await.unwrap().unwrap();
    assert_eq!(publish.purpose, "publish");
    store.press_print(&publish, noon).await.unwrap();
    let issue: serde_json::Value =
        sqlx::query_scalar("SELECT edition FROM press_editions WHERE universe=$1")
            .bind(u.0)
            .fetch_one(&db)
            .await
            .unwrap();
    let articles = issue["articles"].as_array().unwrap();
    assert_eq!(articles.len(), 3);
    assert_eq!(articles[0]["headline"], "A free shot costs a fleet");
    assert_eq!(articles[0]["byline"], original["byline"]);
    assert_eq!(articles[0]["dek"], "The customer supplies the ships.");
    assert_eq!(articles[0]["body"], "One free moonshot. Bring a fleet.");
    assert!(matches!(
        store
            .press_worker_tool(&final_edit, "printed", "edit_copy", &patch, noon)
            .await,
        Err(StoreError::StaleClaim)
    ));
    assert_eq!(articles[1]["section"], "Gazetteer");
    assert_eq!(articles[2]["section"], "Scoreboard");
    for article in &articles[1..] {
        assert_eq!(article["byline"], "The Census Desk");
        let cited:i64=sqlx::query_scalar("SELECT count(*) FROM press_records r JOIN press_observations o ON o.id=(r.data#>>'{sources,0,id}')::uuid WHERE r.id=$1 AND o.universe=$2 AND r.data#>>'{sources,0,kind}'='Observation'").bind(Uuid::parse_str(article["id"].as_str().unwrap()).unwrap()).bind(u.0).fetch_one(&db).await.unwrap();
        assert_eq!(cited, 1);
    }
}

#[tokio::test]
async fn an_interrupted_layout_does_not_resurrect_copy_the_editor_cut() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url)
        .await
        .unwrap()
        .with_newspaper_enabled(true);
    store.migrate().await.unwrap();
    let db = sqlx::PgPool::connect(&url).await.unwrap();
    let u = UniverseId(Uuid::new_v4());
    let accounts = std::array::from_fn(|i| orbit_storage_postgres::MvpAccount {
        name: format!("layout-{u}-{i}"),
        password: Uuid::new_v4().to_string(),
    });
    store
        .bootstrap_mvp_fleets(u, 0, &accounts, &[71; 32])
        .await
        .unwrap();
    let start = DAY_MS + NOON_MS;
    store.press_schedule(u, start).await.unwrap();

    let mut prior_filing = None;
    for (day, review) in [
        "outage before review",
        "outage after short layout",
        "failed final layout",
    ]
    .into_iter()
    .enumerate()
    {
        let noon = start + day as i64 * DAY_MS;
        let production: Uuid = sqlx::query_scalar(
            "INSERT INTO press_production(universe,epoch,deadline)
            SELECT id,epoch,$2 FROM universes WHERE id=$1 ON CONFLICT(universe,epoch,deadline)
            DO UPDATE SET deadline=excluded.deadline RETURNING id",
        )
        .bind(u.0)
        .bind(noon)
        .fetch_one(&db)
        .await
        .unwrap();
        // Start at copy deadline with two already filed reports, before any selection.
        let mut filings = Vec::new();
        for (desk, headline) in [
            ("community", "Under the hammer"),
            ("salvage", "Destined for the cutting room"),
        ] {
            let (turn, byline): (Uuid, String) = sqlx::query_as("WITH reporter AS
                (SELECT id,byline FROM press_staff WHERE universe=$1 AND desk=$2 AND dismissed_at IS NULL),
                turn AS (INSERT INTO press_turns(production,staff,purpose,cause,available_at,finished)
                 SELECT $3,id,'report',$2,$4,true FROM reporter RETURNING id)
                SELECT turn.id,reporter.byline FROM turn,reporter")
                .bind(u.0).bind(desk).bind(production).bind(noon).fetch_one(&db).await.unwrap();
            let id: Uuid = sqlx::query_scalar("INSERT INTO press_filed_copy(turn_id,copy) VALUES($1,$2) RETURNING id")
                .bind(turn).bind(json!({"byline":byline,"headline":headline,"section":desk,"body":"Copy from the reporter."}))
                .fetch_one(&db).await.unwrap();
            filings.push(id);
        }
        if review != "outage before review" {
            let token:Uuid = sqlx::query_scalar("INSERT INTO press_turns(production,staff,purpose,cause,available_at,lease_token,lease_until)
                SELECT $1,id,'edit','edit',$2,gen_random_uuid(),clock_timestamp()+interval '1 minute'
                FROM press_staff WHERE universe=$3 AND desk='editor' RETURNING lease_token")
                .bind(production).bind(noon).bind(u.0).fetch_one(&db).await.unwrap();
            let editor = store.press_turn(token).await.unwrap();
            assert!(matches!(
                store
                    .press_worker_tool(
                        &editor,
                        "other-edition",
                        "edit_copy",
                        &json!({"id":prior_filing,"revision":1,"headline":"Wrong desk proof"}),
                        noon
                    )
                    .await,
                Err(StoreError::NotFound)
            ));
            let accepted = store
                .press_worker_tool(
                    &editor,
                    "accept-one",
                    "select_for_edition",
                    &json!({"articles":[filings[0]]}),
                    noon,
                )
                .await
                .unwrap();
            assert_eq!(accepted["retained"], json!([filings[0]]));
            store
                .press_checkpoint(token, &json!([]), None, true)
                .await
                .unwrap();
            if review == "failed final layout" {
                let final_token: Uuid = sqlx::query_scalar("UPDATE press_turns SET lease_token=gen_random_uuid(),
                    lease_until=clock_timestamp()+interval '1 minute' WHERE production=$1 AND cause='layout:final' RETURNING lease_token")
                    .bind(production).fetch_one(&db).await.unwrap();
                let failed = store.press_turn(final_token).await.unwrap();
                store
                    .press_finish_unfiled(&failed, &json!([]), noon)
                    .await
                    .unwrap();
            }
        }
        assert!(store.press_emergency_print(u, noon).await.unwrap());
        let headlines:Vec<String>=sqlx::query_scalar("SELECT article->>'headline' FROM press_editions e
            CROSS JOIN LATERAL jsonb_array_elements(e.edition->'articles') article WHERE e.universe=$1 AND e.closes_at=$2 ORDER BY 1")
            .bind(u.0).bind(noon).fetch_all(&db).await.unwrap();
        if review == "outage before review" {
            assert_eq!(
                headlines,
                ["Destined for the cutting room", "Under the hammer"]
            );
        } else {
            assert_eq!(headlines, ["Under the hammer"]);
        }
        prior_filing = Some(filings[0]);
    }
}

#[path = "press_worker/reader_feedback.rs"]
mod reader_feedback;
