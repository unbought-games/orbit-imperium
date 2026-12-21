//! A reporter failure must leave the editor's live desk and deadline independent.
//! Run with make test-db DB_SUITES=press_worker.
#![cfg(feature = "test-support")]
use orbit_application::{StoreError, UniverseId};
use orbit_storage_postgres::PgStore;
use orbit_storage_postgres::press_worker::{DAY_MS, NOON_MS, Turn};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const NOON: i64 = DAY_MS + NOON_MS;
const OPEN: i64 = NOON - 3_600_000;

struct Newsroom {
    store: PgStore,
    db: PgPool,
    u: UniverseId,
}

impl Newsroom {
    async fn new() -> Self {
        let url = std::env::var("TEST_DATABASE_URL").unwrap();
        let store = PgStore::connect(&url)
            .await
            .unwrap()
            .with_newspaper_enabled(true);
        store.migrate().await.unwrap();
        let db = PgPool::connect(&url).await.unwrap();
        let u = UniverseId(Uuid::new_v4());
        let accounts = std::array::from_fn(|i| orbit_storage_postgres::MvpAccount {
            name: format!("press-{u}-{i}"),
            password: Uuid::new_v4().to_string(),
        });
        store
            .bootstrap_mvp_fleets(u, 0, &accounts, &[71; 32])
            .await
            .unwrap();
        store.press_schedule(u, OPEN).await.unwrap();
        Self { store, db, u }
    }

    async fn claim(&self, at: i64) -> Turn {
        self.store
            .press_claim(self.u, at)
            .await
            .unwrap()
            .expect("a due desk")
    }

    async fn tool(&self, t: &Turn, call: &str, name: &str, args: Value, at: i64) -> Value {
        self.store
            .press_worker_tool(t, call, name, &args, at)
            .await
            .unwrap()
    }

    async fn finish(&self, t: &Turn) {
        self.store
            .press_checkpoint(t.token, &json!([]), None, true)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn reporters_get_the_interview_receipt_and_the_field_that_prevented_a_write() {
    let n = Newsroom::new().await;
    let editor = n.claim(OPEN).await;
    let writer = n.claim(OPEN).await;
    let story = n
        .tool(
            &writer,
            "lead",
            "open_story",
            json!({"title":"Raids","handoff":"Interview the trader."}),
            OPEN,
        )
        .await;
    let player: Uuid =
        sqlx::query_scalar("SELECT player FROM universe_memberships WHERE universe=$1 LIMIT 1")
            .bind(n.u.0)
            .fetch_one(&n.db)
            .await
            .unwrap();
    let ask = json!({"player":player, "story":story,"question":"What happened?"});
    let receipt = n
        .tool(&writer, "ask", "request_comment", ask.clone(), OPEN)
        .await;
    assert!(receipt["message"].as_str().unwrap().contains("inbox"));
    let interview: Uuid = serde_json::from_value(receipt["interview"].clone()).unwrap();
    assert_eq!(
        n.tool(&writer, "ask", "request_comment", ask, OPEN).await,
        receipt
    );
    n.finish(&editor).await;
    n.finish(&writer).await;
    while let Some(t) = n.store.press_claim(n.u, OPEN).await.unwrap() {
        n.finish(&t).await;
    }
    let at = OPEN + 1;
    let reply = Uuid::new_v4();
    sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES($1,$2,$3,'Reply',$4,$5)")
        .bind(reply).bind(n.u.0).bind(writer.epoch).bind(at).bind(json!({"interview":interview,"body":"We saw the raid."})).execute(&n.db).await.unwrap();
    n.store.press_schedule(n.u, at).await.unwrap();
    let awake = loop {
        let t = n.claim(at).await;
        if t.staff == writer.staff {
            break t;
        }
        n.finish(&t).await;
    };
    let inbox = n
        .tool(
            &awake,
            "inbox",
            "search_newsroom",
            json!({"kind":"Reply"}),
            at,
        )
        .await;
    assert_eq!(inbox["results"][0]["id"], json!(reply));
    let missing = Uuid::new_v4();
    let note = json!({"story":story,"body":"Keep this lead","sources":[{"kind":"Observation","id":missing}]});
    let err = n
        .store
        .press_worker_tool(&awake, "bad-source", "create_note", &note, at)
        .await
        .unwrap_err();
    assert!(
        matches!(err,StoreError::PressFiling(ref detail) if detail.contains("sources[0]") && detail.contains(&missing.to_string()) && detail.contains("Observation"))
    );
    let change = json!({"story":story,"title":"Raids","handoff":"Check the numbers.","closed":false,"revision":4,"sources":[]});
    let err = n
        .store
        .press_worker_tool(&awake, "stale", "revise_story", &change, at)
        .await
        .unwrap_err();
    assert!(
        matches!(err,StoreError::PressFiling(ref detail) if detail.contains("revision 4") && detail.contains("current revision is 1"))
    );
    let malformed = json!({"story":story,"body":"Keep this lead","sources":[{"kind":"Observation","id":"invalid"}]});
    let err = n
        .store
        .press_worker_tool(&awake, "bad-uuid", "create_note", &malformed, at)
        .await
        .unwrap_err();
    assert!(matches!(err,StoreError::PressFiling(ref detail) if detail.contains("sources[0].id")));
}

#[tokio::test]
async fn lease_takeover_replays_the_saved_filing_and_fences_its_predecessor() {
    let n = Newsroom::new().await;
    // An older worker could leave the briefing in a day-long step-limit hold.
    // Its saved work must be eligible immediately after upgrading.
    sqlx::query("UPDATE press_turns SET retry_after=now()+interval '1 day',last_failure='press_turn_step_limit' WHERE production IN (SELECT id FROM press_production WHERE universe=$1) AND cause='brief'")
        .bind(n.u.0).execute(&n.db).await.unwrap();
    let editor = n.claim(OPEN).await;
    assert_eq!(editor.desk, "editor");
    let mut peers = Vec::new();
    while let Some(t) = n.store.press_claim(n.u, OPEN).await.unwrap() {
        peers.push(t);
    }
    assert_eq!(peers.len(), 3);
    let draft = json!({"section":"Editor's desk","headline":"The editor reports","body":"An original dispatch."});
    let pending = json!([{"type":"function_call","call_id":"one","name":"file_story","arguments":draft.to_string()}]);
    let history = json!([{"press_at":OPEN}]);
    n.store
        .press_checkpoint(editor.token, &history, Some(&pending), false)
        .await
        .unwrap();
    let receipt = n
        .tool(&editor, "one", "file_story", draft.clone(), OPEN)
        .await;
    sqlx::query(
        "UPDATE press_turns SET lease_until=clock_timestamp()-interval '1 second' WHERE id=$1",
    )
    .bind(editor.id)
    .execute(&n.db)
    .await
    .unwrap();
    let takeover = n.claim(OPEN).await;
    assert_eq!(takeover.id, editor.id);
    assert_ne!(takeover.token, editor.token);
    assert_eq!(takeover.pending, Some(pending));
    assert_eq!(takeover.history, history);
    assert!(matches!(
        n.store
            .press_worker_tool(&editor, "one", "file_story", &draft, OPEN)
            .await,
        Err(StoreError::StaleClaim)
    ));
    assert_eq!(
        n.tool(&takeover, "one", "file_story", draft, OPEN).await,
        receipt
    );
    let filings: i64 =
        sqlx::query_scalar("SELECT count(*) FROM press_filed_copy WHERE author_turn_id=$1")
            .bind(editor.id)
            .fetch_one(&n.db)
            .await
            .unwrap();
    assert_eq!(filings, 1);
}

#[tokio::test]
async fn fresh_sources_and_six_filings_remain_editable_with_an_unfinished_reporter() {
    let n = Newsroom::new().await;
    let meeting = n.claim(OPEN).await;
    let pip = n.claim(OPEN).await;
    let cass = n.claim(OPEN).await;
    let vera = n.claim(OPEN).await;
    assert_eq!(
        (&pip.desk[..], &cass.desk[..], &vera.desk[..]),
        ("community", "diplomacy", "salvage")
    );
    n.finish(&meeting).await;
    n.store
        .press_release(vera.token, "press_provider_incomplete")
        .await
        .unwrap();
    let at = OPEN + 60_000;
    let tip = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES($1,$2,$3,'Tip',$4,$5)",
    )
    .bind(tip)
    .bind(n.u.0)
    .bind(pip.epoch)
    .bind(at)
    .bind(json!({"body":"I lost 550 cargo ships."}))
    .execute(&n.db)
    .await
    .unwrap();
    for (clock, expected) in [(OPEN, 0), (at, 1)] {
        let result = n
            .tool(
                &pip,
                &format!("read-{clock}"),
                "search_newsroom",
                json!({"kind":"Tip"}),
                clock,
            )
            .await;
        assert_eq!(result["results"].as_array().unwrap().len(), expected);
    }
    let draft = |i| {
        json!({"section":"Dispatches","headline":format!("Filing {i}"),"body":"Parked fleets were hit.",
        "sources":[{"kind":"Tip","id":tip}]})
    };
    let mut ids = vec![];
    for i in 0..6 {
        let t = if i == 0 { &cass } else { &pip };
        let r = n
            .tool(t, &format!("file-{i}"), "file_story", draft(i), at)
            .await;
        ids.push(r["filed"].clone());
    }
    // A delayed or still-running reporter cannot exclude another staff member.
    n.store.press_schedule(n.u, at).await.unwrap();
    let editor = loop {
        let due = n.claim(at).await;
        if due.desk == "editor" {
            break due;
        }
        // Leave any newly woken reporter leased and unfinished. The editor
        // must still be claimable regardless of the order of ready desks.
    };
    let list = n.tool(&editor, "list", "list_copy", json!({}), at).await;
    assert_eq!(list.as_array().unwrap().len(), 6);
    n.tool(
        &editor,
        "first",
        "select_for_edition",
        json!({"articles":ids}),
        at,
    )
    .await;
    let overruled = &ids[5];
    let patch = json!({"id":overruled,"revision":1,"section":"Salvage","headline":"550 cargos destroyed","body":"All 550 were parked."});
    let edit = n
        .tool(&editor, "polish", "edit_copy", patch.clone(), at)
        .await;
    assert_eq!(edit["revision"], 2);
    assert_eq!(
        n.tool(&editor, "polish", "edit_copy", patch.clone(), at)
            .await,
        edit
    );
    assert!(matches!(
        n.store
            .press_worker_tool(&editor, "stale-revision", "edit_copy", &patch, at)
            .await,
        Err(StoreError::PressFiling(_))
    ));
    let own=n.tool(&editor,"signed","file_story",json!({"section":"Editorial","headline":"From the editor","body":"Send your account of the raids."}),at).await;
    let lineup =
        json!({"articles":[overruled,own["filed"]],"masthead":"The Sunday Record","figures":[]});
    n.tool(&editor, "latest", "select_for_edition", lineup, at)
        .await;
    // Simulate editor interruption too. The clock needs no agent lease to print.
    n.store
        .press_release(editor.token, "press_provider_incomplete")
        .await
        .unwrap();
    assert!(!n.store.press_close_due(n.u, NOON - 1).await.unwrap());
    let (a, b) = tokio::join!(
        n.store.press_close_due(n.u, NOON),
        n.store.press_close_due(n.u, NOON)
    );
    assert_ne!(a.unwrap(), b.unwrap());
    let issue: Value =
        sqlx::query_scalar("SELECT edition FROM press_editions WHERE universe=$1 AND closes_at=$2")
            .bind(n.u.0)
            .bind(NOON)
            .fetch_one(&n.db)
            .await
            .unwrap();
    assert_eq!(issue["masthead"], "The Sunday Record");
    assert_eq!(issue["figures"], json!([]));
    let stories = issue["articles"].as_array().unwrap();
    assert_eq!(stories.len(), 2);
    assert_eq!(stories[0]["headline"], "550 cargos destroyed");
    assert_eq!(stories[0]["section"], "Salvage");
    assert_eq!(stories[0]["byline"], pip.byline);
    assert_eq!(stories[1]["byline"], editor.byline);
    assert_eq!(stories[1]["headline"], "From the editor");
    assert!(matches!(
        n.store
            .press_worker_tool(&pip, "late", "file_story", &draft(8), NOON)
            .await,
        Err(StoreError::StaleClaim)
    ));
}

#[tokio::test]
async fn no_saved_lineup_records_a_miss_once_and_opens_the_next_edition() {
    let n = Newsroom::new().await;
    let editor = n.claim(OPEN).await;
    let r=n.tool(&editor,"file","file_story",json!({"headline":"Held for verification","body":"An unconfirmed lead.","section":"Local"}),OPEN).await;
    n.tool(
        &editor,
        "accept",
        "select_for_edition",
        json!({"articles":[r["filed"]]}),
        OPEN,
    )
    .await;
    n.tool(
        &editor,
        "cut",
        "select_for_edition",
        json!({"articles":[]}),
        OPEN,
    )
    .await;
    assert!(n.store.press_close_due(n.u, NOON).await.unwrap());
    assert!(!n.store.press_close_due(n.u, NOON).await.unwrap());
    assert!(n.store.press_closed_today(n.u, NOON).await.unwrap());
    assert!(!n.store.press_printed_today(n.u, NOON).await.unwrap());
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM press_editions WHERE universe=$1")
        .bind(n.u.0)
        .fetch_one(&n.db)
        .await
        .unwrap();
    assert_eq!(count, 0);
    n.store.press_schedule(n.u, NOON + 1).await.unwrap();
    assert_eq!(n.claim(NOON + 1).await.deadline, NOON + DAY_MS);
}

#[tokio::test]
async fn a_broken_saved_filing_does_not_poison_the_other_articles_or_the_next_deadline() {
    let n = Newsroom::new().await;
    let editor = n.claim(OPEN).await;
    let draft =
        |headline: &str| json!({"section":"Local","headline":headline,"body":"From the desk."});
    let broken = n
        .tool(
            &editor,
            "broken",
            "file_story",
            draft("Broken archive source"),
            OPEN,
        )
        .await["filed"]
        .clone();
    let valid = n
        .tool(&editor, "valid", "file_story", draft("On the record"), OPEN)
        .await["filed"]
        .clone();
    n.tool(
        &editor,
        "choose",
        "select_for_edition",
        json!({"articles":[broken,valid]}),
        OPEN,
    )
    .await;
    sqlx::query("UPDATE press_filed_copy SET copy='{}' WHERE id=$1")
        .bind(Uuid::parse_str(broken.as_str().unwrap()).unwrap())
        .execute(&n.db)
        .await
        .unwrap();
    assert!(n.store.press_close_due(n.u, NOON).await.unwrap());
    let (edition, detail): (Value, Value) = sqlx::query_as(
        "SELECT e.edition,p.close_detail FROM press_editions e JOIN press_production p
        ON (p.universe,p.epoch,p.deadline)=(e.universe,e.epoch,e.closes_at) WHERE p.id=$1",
    )
    .bind(editor.production)
    .fetch_one(&n.db)
    .await
    .unwrap();
    assert_eq!(edition["articles"].as_array().unwrap().len(), 1);
    assert_eq!(edition["headline"], "On the record");
    assert_eq!(detail["omitted"][0]["draft"], broken);
    assert_eq!(detail["saved_lineup"], json!([broken, valid]));
    n.store.press_schedule(n.u, NOON + 1).await.unwrap();
    assert_eq!(n.claim(NOON + 1).await.deadline, NOON + DAY_MS);
}

#[path = "press_worker/reader_feedback.rs"]
mod reader_feedback;

#[path = "press_worker/staff_autonomy.rs"]
mod staff_autonomy;

#[tokio::test]
async fn changing_wire_coalesces_editor_rounds_then_delivers_the_latest_sources() {
    let n = Newsroom::new().await;
    let editor = n.claim(OPEN).await;
    let staff = editor.staff;
    let epoch = editor.epoch;
    n.finish(&editor).await;
    while let Some(t) = n.store.press_claim(n.u, OPEN).await.unwrap() {
        n.finish(&t).await;
    }
    // Ignore initial seed snapshots, so every subsequent wake has a known cause.
    for i in 1..=5 {
        let at = OPEN + i;
        sqlx::query(
            "INSERT INTO press_records(id,universe,epoch,kind,at_ms,data)
            VALUES(gen_random_uuid(),$1,$2,'Tip',$3,$4)",
        )
        .bind(n.u.0)
        .bind(epoch)
        .bind(at)
        .bind(json!({"body":format!("Update {i}")}))
        .execute(&n.db)
        .await
        .unwrap();
        n.store.press_schedule(n.u, at).await.unwrap();
        let mut chosen = None;
        while let Some(t) = n.store.press_claim(n.u, at).await.unwrap() {
            if t.staff == staff {
                chosen = Some(t);
                break;
            }
            n.finish(&t).await;
        }
        let t = chosen.expect("the editor gets another round");
        assert!(t.id != editor.id);
        n.store
            .press_yield(t.token, &json!([{"press_at":OPEN+1}]))
            .await
            .unwrap();
        let opens:i64=sqlx::query_scalar("SELECT count(*) FROM press_turns WHERE staff=$1 AND NOT finished AND cause LIKE 'inbox:%'")
            .bind(staff).fetch_one(&n.db).await.unwrap();
        assert_eq!(opens, 1);
        if i == 5 {
            // Finish this inbox; the next session sees the sources that arrived
            // while the editor's conversation was in progress.
            sqlx::query("UPDATE press_turns SET finished=true WHERE id=$1")
                .bind(t.id)
                .execute(&n.db)
                .await
                .unwrap();
        }
    }
    n.store.press_schedule(n.u, OPEN + 6).await.unwrap();
    let wakes: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM press_turns WHERE staff=$1 AND NOT finished AND cause LIKE 'inbox:%'",
    )
    .bind(staff)
    .fetch_one(&n.db)
    .await
    .unwrap();
    assert_eq!(wakes, 1);
}

#[tokio::test]
async fn newsroom_search_pages_through_records_sharing_one_timestamp() {
    let n = Newsroom::new().await;
    let editor = n.claim(OPEN).await;
    for i in 0..3 {
        sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES(gen_random_uuid(),$1,$2,'Tip',$3,$4)")
            .bind(n.u.0).bind(editor.epoch).bind(OPEN).bind(json!({"body":format!("Tip {i}")})).execute(&n.db).await.unwrap();
    }
    let mut seen = std::collections::HashSet::new();
    let mut input = json!({"kind":"Tip","limit":1});
    for i in 0..3 {
        let page = n
            .tool(
                &editor,
                &format!("page-{i}"),
                "search_newsroom",
                input.clone(),
                OPEN,
            )
            .await;
        assert!(seen.insert(page["results"][0]["id"].as_str().unwrap().to_owned()));
        if i < 2 {
            input["before"] = page["next_before"].clone();
        } else {
            assert!(page["next_before"].is_null());
        }
    }
}

#[tokio::test]
async fn historical_lookup_returns_only_the_latest_sample_known_at_the_rehearsal_clock() {
    let n = Newsroom::new().await;
    let mut t = n.claim(OPEN).await;
    t.history = json!([{"controlled_clock":true, "press_at":OPEN}]);
    let planet = Uuid::new_v4();
    for (at, name) in [(OPEN - 1, "Previous name"), (OPEN + 1, "New name")] {
        sqlx::query("INSERT INTO press_observations(universe,epoch,source_key,kind,source,observed_at,recorded_at,facts) VALUES($1,$2,$3,'public_lookup','Galaxy',$4,$4,$5)")
            .bind(t.universe).bind(t.epoch).bind(format!("lookup:{planet}:{at}:planet"))
            .bind(at).bind(json!({"name":name,"coordinates":{"galaxy":1,"system":18,"position":7}}))
            .execute(&n.db).await.unwrap();
    }
    let args = json!({"id":planet,"kind":"planet"});
    let earlier = n
        .tool(&t, "earlier", "look_up_universe", args.clone(), OPEN)
        .await;
    let later = n
        .tool(&t, "later", "look_up_universe", args, OPEN + 2)
        .await;
    assert_eq!(earlier["results"][0]["facts"]["name"], "Previous name");
    assert_eq!(later["results"][0]["facts"]["name"], "New name");
    assert_eq!(later["results"][0]["observed_at"], OPEN + 1);
}

#[tokio::test]
async fn a_missing_recipient_viewer_head_does_not_cancel_the_edition_or_its_notice() {
    let n = Newsroom::new().await;
    let t = n.claim(OPEN).await;
    let player: Uuid = sqlx::query_scalar(
        "SELECT player FROM universe_memberships WHERE universe=$1 ORDER BY player LIMIT 1",
    )
    .bind(n.u.0)
    .fetch_one(&n.db)
    .await
    .unwrap();
    sqlx::query("DELETE FROM viewer_heads WHERE universe=$1 AND player=$2")
        .bind(n.u.0)
        .bind(player)
        .execute(&n.db)
        .await
        .unwrap();
    let filing = n
        .tool(
            &t,
            "story",
            "file_story",
            json!({"section":"News","headline":"Fleet returns","body":"All ships accounted for."}),
            OPEN,
        )
        .await;
    n.tool(
        &t,
        "save",
        "select_for_edition",
        json!({"articles":[filing["filed"]]}),
        OPEN,
    )
    .await;
    assert!(n.store.press_close_due(n.u, NOON).await.unwrap());
    let (headline,notified):(String,bool)=sqlx::query_as("SELECT e.edition->>'headline',EXISTS(SELECT FROM press_notices n WHERE n.subject=e.id AND n.player=$2 AND n.kind='Edition') FROM press_editions e WHERE e.universe=$1 AND e.closes_at=$3")
        .bind(n.u.0).bind(player).bind(NOON).fetch_one(&n.db).await.unwrap();
    assert_eq!(headline, "Fleet returns");
    assert!(notified);
}

#[tokio::test]
async fn rehearsal_pass_visits_each_original_session_once_and_defers_a_new_commission() {
    let n = Newsroom::new().await;
    let mut sessions = n
        .store
        .press_rehearsal_sessions(n.u, NOON, OPEN)
        .await
        .unwrap();
    let original = sessions.clone();
    assert_eq!(original.len(), 4);
    let mut served = Vec::new();
    while let Some(turn) = n
        .store
        .press_claim_from(n.u, OPEN, Some(NOON), Some(&sessions))
        .await
        .unwrap()
    {
        assert!(original.contains(&turn.id) && !served.contains(&turn.id));
        served.push(turn.id);
        sessions.retain(|id| *id != turn.id);
        n.tool(
            &turn,
            "new-work",
            "schedule_wake",
            json!({"at_ms":OPEN,"assignment":"Continue investigating."}),
            OPEN,
        )
        .await;
        n.store
            .press_yield(turn.token, &json!([{"press_at":OPEN}]))
            .await
            .unwrap();
    }
    assert_eq!(served.len(), original.len());
    let next = n
        .store
        .press_rehearsal_sessions(n.u, NOON, OPEN)
        .await
        .unwrap();
    assert!(served.iter().all(|id| next.contains(id)));
    assert_eq!(next.len(), 2 * original.len());
}
#[path = "press_worker/edition.rs"]
mod edition;
