//! Regression: the displayed selection is committed in one database operation,
//! without the gameplay request's 16 KiB limit or mutations outside the selection.
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use orbit_application::*;
use orbit_engine::ReportId;
use orbit_storage_postgres::{MvpAccount, PgStore};
use serde_json::json;
use tower::ServiceExt;
use uuid::Uuid;

#[tokio::test]
async fn displayed_reports_are_atomic_private_idempotent_and_not_limited_to_400() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url).await.unwrap();
    store.migrate().await.unwrap();
    let universe = UniverseId(Uuid::new_v4());
    let accounts = std::array::from_fn(|i| MvpAccount {
        name: format!("read-{i}"),
        password: Uuid::new_v4().to_string(),
    });
    store
        .bootstrap_mvp_fleets(universe, 1000, &accounts, &[93; 32])
        .await
        .unwrap();
    store.set_test_time(1000).await.unwrap();
    let sessions = SessionService::new(store.clone());
    let login = sessions
        .login(&accounts[0].name, &accounts[0].password, None)
        .await
        .unwrap();
    let other = sessions
        .login(&accounts[1].name, &accounts[1].password, None)
        .await
        .unwrap();
    let a = store
        .current_binding(login.session.account, universe)
        .await
        .unwrap()
        .0;
    let b = store
        .current_binding(other.session.account, universe)
        .await
        .unwrap()
        .0;
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let ids: Vec<_> = (0..5001).map(|_| Uuid::new_v4()).collect();
    sqlx::query("INSERT INTO mission_reports(universe,id,event,kind,at_ms,data) SELECT $1,id,id,'Espionage',1000,$3 FROM UNNEST($2::uuid[]) id")
        .bind(universe.0).bind(&ids).bind(json!({"payloads":{a.player.to_string():{"kind":"Espionage","resources":{"visibility":"Unknown"}}}}))
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO mission_report_recipients(report,recipient,created_revision,read,hidden,starred) SELECT id,$1,1,false,true,true FROM UNNEST($2::uuid[]) id")
        .bind(a.player.0).bind(&ids).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO mission_report_recipients(report,recipient,created_revision) VALUES($1,$2,1)",
    )
    .bind(ids[0])
    .bind(b.player.0)
    .execute(&pool)
    .await
    .unwrap();
    let foreign = Uuid::new_v4();
    sqlx::query("INSERT INTO mission_reports(universe,id,event,kind,at_ms,data) VALUES($1,$2,$2,'Espionage',1000,'{}')")
        .bind(universe.0).bind(foreign).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO mission_report_recipients(report,recipient,created_revision) VALUES($1,$2,1)",
    )
    .bind(foreign)
    .bind(b.player.0)
    .execute(&pool)
    .await
    .unwrap();
    let token = Uuid::new_v4();
    sqlx::query("INSERT INTO mission_report_shares(report,recipient,epoch,token,options,names_at_publication) VALUES($1,$2,$3,$4,$5,'{}')")
        .bind(ids[0]).bind(a.player.0).bind(a.epoch.0).bind(token).bind(json!({"include_identity":false,"include_coordinates":false}))
        .execute(&pool).await.unwrap();
    let app = orbit_transport_http::router(
        store.clone(),
        orbit_transport_http::HttpConfig {
            account_url: None,
            origin: "http://localhost".into(),
            assets: "/absent".into(),
            login_per_minute: 100,
            signup: None,
            signup_per_minute: 100,
            legacy_signup_enabled: false,
            wake: None,
            observer: None,
        },
    );
    let request = |binding, reports: Vec<Uuid>, csrf: bool| {
        let mut req = Request::post(format!("/v1/universes/{universe}/reports/read"))
            .header("content-type", "application/json")
            .header("origin", "http://localhost")
            .header("cookie", format!("orbit_session={}", login.token));
        if csrf {
            req = req.header("x-csrf-token", &login.session.csrf);
        }
        req.body(Body::from(
            json!({"context":{"binding":binding,"request_id":Uuid::new_v4()},"reports":reports})
                .to_string(),
        ))
        .unwrap()
    };
    for (binding, reports, csrf, expected) in [
        (a, vec![ids[0]], false, StatusCode::FORBIDDEN),
        (b, vec![ids[0]], true, StatusCode::NOT_FOUND),
        (a, vec![ids[0], foreign], true, StatusCode::NOT_FOUND),
        (a, vec![ids[0], Uuid::new_v4()], true, StatusCode::NOT_FOUND),
        (
            Binding {
                epoch: Epoch(Uuid::new_v4()),
                ..a
            },
            vec![ids[0]],
            true,
            StatusCode::CONFLICT,
        ),
        (a, vec![], true, StatusCode::BAD_REQUEST),
        (a, vec![ids[0]; 10001], true, StatusCode::BAD_REQUEST),
    ] {
        let response = app
            .clone()
            .oneshot(request(binding, reports, csrf))
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
        let read: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM mission_report_recipients WHERE recipient=$1 AND read",
        )
        .bind(a.player.0)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(read, 0, "a rejected batch must change nothing");
    }
    let mut shown = ids[..50].to_vec();
    shown.push(ids[0]); // duplicate selections are harmless
    let response = app.clone().oneshot(request(a, shown, true)).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let result: ReportsReadResult =
        serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(result.items.len(), 50);
    assert!(result.items.iter().all(|h| h.read && h.hidden && h.starred));
    assert!(
        result
            .items
            .iter()
            .find(|h| h.id.0 == ids[0])
            .unwrap()
            .shared
    );
    let read: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM mission_report_recipients WHERE recipient=$1 AND read",
    )
    .bind(a.player.0)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(read, 50, "unloaded history remains unread");
    let mut last_revision = String::new();
    for retry in [false, true] {
        let response = app
            .clone()
            .oneshot(request(a, ids[..5000].to_vec(), true))
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            StatusCode::OK,
            "a large displayed list must not hit the old body limit"
        );
        let result: ReportsReadResult =
            serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        assert_eq!(result.items.len(), 5000);
        assert!(result.items.iter().all(|h| h.read && h.hidden && h.starred));
        if retry {
            assert_eq!(
                result.viewer_revision, last_revision,
                "retry must not generate another invalidation"
            );
        }
        last_revision = result.viewer_revision;
    }
    for (recipient, report) in [(a.player, ids[5000]), (b.player, ids[0])] {
        let read: bool = sqlx::query_scalar(
            "SELECT read FROM mission_report_recipients WHERE recipient=$1 AND report=$2",
        )
        .bind(recipient.0)
        .bind(report)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(
            !read,
            "unselected reports and other recipients remain unchanged"
        );
    }
    let updates: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM game_updates WHERE universe=$1 AND player=$2 AND kind='invalidate'",
    )
    .bind(universe.0)
    .bind(a.player.0)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(updates, 2, "each real change invalidates other tabs");
    // Hold a concurrent archive/star change at its row lock, then release it
    // after the read transaction has demonstrably reached the same lock.
    let mut held = pool.begin().await.unwrap();
    sqlx::query("UPDATE mission_report_recipients SET hidden=false,starred=false WHERE recipient=$1 AND report=$2")
        .bind(a.player.0).bind(ids[5000]).execute(&mut *held).await.unwrap();
    let game = GameService::new(store.clone());
    let selected = ReportsReadRequest {
        context: QueryContext {
            binding: a,
            request_id: Uuid::new_v4(),
        },
        reports: vec![ReportId(ids[5000])],
    };
    let pending = tokio::spawn(async move {
        game.mark_reports_read(
            Principal {
                account: a.account,
                player: a.player,
                universe,
            },
            selected,
        )
        .await
    });
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            let waiting: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE 'SELECT p.report FROM mission_report_recipients%')")
                .fetch_one(&pool).await.unwrap();
            if waiting { break; }
            tokio::task::yield_now().await;
        }
    }).await.unwrap();
    held.commit().await.unwrap();
    let result = pending.await.unwrap().unwrap();
    assert!(result.items[0].read && !result.items[0].hidden && !result.items[0].starred);
    pool.close().await;
}

#[tokio::test]
async fn mixed_inbox_read_is_atomic_private_and_pinned_to_the_displayed_message() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url)
        .await
        .unwrap()
        .with_newspaper_enabled(true);
    store.migrate().await.unwrap();
    let universe = UniverseId(Uuid::new_v4());
    let accounts = std::array::from_fn(|i| MvpAccount {
        name: format!("bulk-mail-{i}"),
        password: Uuid::new_v4().to_string(),
    });
    store
        .bootstrap_mvp_fleets(universe, 1000, &accounts, &[93; 32])
        .await
        .unwrap();
    store.set_test_time(1000).await.unwrap();
    let sessions = SessionService::new(store.clone());
    let login = sessions
        .login(&accounts[0].name, &accounts[0].password, None)
        .await
        .unwrap();
    let other = sessions
        .login(&accounts[1].name, &accounts[1].password, None)
        .await
        .unwrap();
    let a = store
        .current_binding(login.session.account, universe)
        .await
        .unwrap()
        .0;
    let b = store
        .current_binding(other.session.account, universe)
        .await
        .unwrap()
        .0;
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let [
        report,
        conversation,
        shown,
        later,
        alliance,
        application,
        circular,
        notice,
        foreign,
    ] = std::array::from_fn(|_| Uuid::new_v4());
    let payload = json!({"kind":"Espionage","resources":{"visibility":"Unknown"}});
    sqlx::query("INSERT INTO mission_reports(universe,id,event,kind,at_ms,data) VALUES($1,$2,$2,'Espionage',1000,$3)")
        .bind(universe.0).bind(report)
        .bind(json!({"payloads":{a.player.to_string(): &payload, b.player.to_string(): &payload}}))
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO mission_report_recipients(report,recipient,created_revision) VALUES ($1,$2,1),($1,$3,1)")
        .bind(report).bind(a.player.0).bind(b.player.0).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO conversations VALUES ($1,$2,$3,LEAST($4::uuid,$5::uuid),GREATEST($4,$5),1000)",
    )
    .bind(conversation)
    .bind(universe.0)
    .bind(a.epoch.0)
    .bind(a.player.0)
    .bind(b.player.0)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO conversation_messages VALUES ($1,$3,1,$4,'shown',1000),($2,$3,2,$4,'later',1001)")
        .bind(shown).bind(later).bind(conversation).bind(b.player.0).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO alliances(universe,epoch,id,name,tag,leader,recruitment,public_text,revision,roles,posts,audit) VALUES ($1,$2,$3,'Inbox test','BOX',$4,'Application','',1,'[]','[]','[]')")
        .bind(universe.0).bind(a.epoch.0).bind(alliance).bind(a.player.0).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO alliance_memberships(universe,epoch,player,alliance,joined_at,roles) VALUES($1,$2,$3,$4,1000,'[]')")
        .bind(universe.0).bind(a.epoch.0).bind(a.player.0).bind(alliance).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO alliance_applications(id,universe,epoch,alliance,player,text,created_at,notified_reviewers) VALUES($1,$2,$3,$4,$5,'',1000,ARRAY[$6::uuid])")
        .bind(application).bind(universe.0).bind(a.epoch.0).bind(alliance).bind(b.player.0).bind(a.player.0).execute(&pool).await.unwrap();
    let circulars: Vec<_> = std::iter::once(circular)
        .chain((1..32).map(|_| Uuid::new_v4()))
        .collect();
    sqlx::query("INSERT INTO alliance_circulars SELECT id,$2,$3,$4,'Inbox test','BOX',$5,'shown',1000 FROM unnest($1::uuid[]) id")
        .bind(&circulars).bind(universe.0).bind(a.epoch.0).bind(alliance).bind(b.player.0).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO alliance_circular_recipients(circular,player) SELECT id, player FROM unnest($1::uuid[]) id CROSS JOIN unnest($2::uuid[]) player")
        .bind(&circulars).bind([a.player.0,b.player.0]).execute(&pool).await.unwrap();
    // Measure committed SQL statement boundaries independently of elapsed time.
    // The runner drops this isolated database after the suite.
    sqlx::raw_sql("
        CREATE TABLE inbox_test_updates (rows_changed bigint);
        CREATE FUNCTION inbox_test_count_update() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            INSERT INTO inbox_test_updates SELECT count(*) FROM changed_rows;
            RETURN NULL;
        END $$;
        CREATE TRIGGER inbox_test_count_update AFTER UPDATE ON alliance_circular_recipients
        REFERENCING NEW TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION inbox_test_count_update();
    ").execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO press_notices(id,universe,epoch,player,at_ms,subject,kind) VALUES($1,$3,$4,$5,1000,$1,'Edition'),($2,$3,$4,$6,1000,$2,'Edition')")
        .bind(notice).bind(foreign).bind(universe.0).bind(a.epoch.0).bind(a.player.0).bind(b.player.0).execute(&pool).await.unwrap();
    let app = orbit_transport_http::router(
        store,
        orbit_transport_http::HttpConfig {
            account_url: None,
            origin: "http://localhost".into(),
            assets: "/absent".into(),
            login_per_minute: 100,
            signup: None,
            signup_per_minute: 100,
            legacy_signup_enabled: false,
            wake: None,
            observer: None,
        },
    );
    let mut targets = vec![
        json!({"type":"ReadReport","report":report}),
        json!({"type":"Read","player":b.player,"message":shown}),
        json!({"type":"ReadApplication","application":application}),
        json!({"type":"ReadPressNotice","notice":notice}),
    ];
    targets.extend(
        circulars
            .iter()
            .map(|id| json!({"type":"ReadCircular","circular":id})),
    );
    let revision = || {
        sqlx::query_scalar::<_, i64>(
            "SELECT revision FROM viewer_heads WHERE universe=$1 AND player=$2",
        )
        .bind(universe.0)
        .bind(a.player.0)
        .fetch_one(&pool)
    };
    let before = revision().await.unwrap();
    for (invalid, expected) in [
        (true, StatusCode::NOT_FOUND),
        (false, StatusCode::OK),
        (false, StatusCode::OK),
    ] {
        let mut selection = targets.clone();
        selection.push(if invalid {
            json!({"type":"ReadPressNotice","notice":foreign})
        } else {
            targets[1].clone()
        });
        let response = app.clone().oneshot(Request::post(format!("/v1/universes/{universe}/inbox/read"))
            .header("content-type","application/json").header("origin","http://localhost")
            .header("cookie",format!("orbit_session={}",login.token)).header("x-csrf-token",&login.session.csrf)
            .body(Body::from(json!({"context":{"binding":a,"request_id":Uuid::new_v4()},"targets":selection}).to_string())).unwrap()).await.unwrap();
        assert_eq!(response.status(), expected);
        let read = !invalid;
        let observed: (bool,i64,bool,bool,bool) = sqlx::query_as("SELECT
            (SELECT read FROM mission_report_recipients WHERE recipient=$1 AND report=$2),
            COALESCE((SELECT last_read_sequence FROM conversation_player_state WHERE player=$1 AND conversation=$3),0),
            (SELECT read_at IS NOT NULL FROM alliance_circular_recipients WHERE player=$1 AND circular=$4),
            (SELECT $1=ANY(notice_read_by) FROM alliance_applications WHERE id=$5),
            (SELECT read_at IS NOT NULL FROM press_notices WHERE id=$6)")
            .bind(a.player.0).bind(report).bind(conversation).bind(circular).bind(application).bind(notice).fetch_one(&pool).await.unwrap();
        assert_eq!(observed, (read, i64::from(read), read, read, read));
        assert_eq!(revision().await.unwrap(), before + i64::from(read));
    }
    let statement_sizes: Vec<i64> =
        sqlx::query_scalar("SELECT rows_changed FROM inbox_test_updates WHERE rows_changed > 0")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        statement_sizes,
        [32],
        "all circulars must be marked in one SQL update"
    );
    let other_read: (bool,bool,bool) = sqlx::query_as("SELECT
        (SELECT read FROM mission_report_recipients WHERE recipient=$1 AND report=$2),
        (SELECT read_at IS NOT NULL FROM alliance_circular_recipients WHERE player=$1 AND circular=$3),
        (SELECT read_at IS NOT NULL FROM press_notices WHERE id=$4)")
        .bind(b.player.0).bind(report).bind(circular).bind(foreign).fetch_one(&pool).await.unwrap();
    assert_eq!(other_read, (false, false, false));

    // Exercise the same displayed items through the journaled social command route.
    let folder_request = |command_id, kind: &str, targets: &[serde_json::Value]| {
        Request::post(format!("/v1/universes/{universe}/social/commands"))
            .header("content-type", "application/json")
            .header("origin", "http://localhost")
            .header("cookie", format!("orbit_session={}", login.token))
            .header("x-csrf-token", &login.session.csrf)
            .body(Body::from(
                json!({"context":{"binding":a,"request_id":Uuid::new_v4()},
                "command_id": command_id, "action": {"type":kind,"targets":targets}})
                .to_string(),
            ))
            .unwrap()
    };
    let mut selected = vec![
        json!({"type":"Conversation","player":b.player,"message":shown}),
        json!({"type":"Report","report":report}),
        json!({"type":"PressNotice","notice":notice}),
    ];
    selected.extend(
        circulars
            .iter()
            .map(|id| json!({"type":"Circular","circular":id})),
    );
    let mut foreign_selection = selected.clone();
    foreign_selection.push(json!({"type":"PressNotice","notice":foreign}));
    let read_revision = revision().await.unwrap();
    let archive_id = Uuid::new_v4();
    for (kind, command, selection, status, hidden, moves) in [
        (
            "ArchiveInbox",
            Uuid::new_v4(),
            &foreign_selection,
            StatusCode::NOT_FOUND,
            false,
            0,
        ),
        (
            "ArchiveInbox",
            archive_id,
            &selected,
            StatusCode::OK,
            true,
            1,
        ),
        (
            "RestoreInbox",
            Uuid::new_v4(),
            &selected,
            StatusCode::OK,
            false,
            2,
        ),
        // A delayed retry after restoration cannot move items back to the archive.
        (
            "ArchiveInbox",
            archive_id,
            &selected,
            StatusCode::OK,
            false,
            2,
        ),
    ] {
        let response = app
            .clone()
            .oneshot(folder_request(command, kind, selection))
            .await
            .unwrap();
        assert_eq!(response.status(), status);
        for (recipient, expected_flags) in [(a.player, (hidden, true)), (b.player, (false, false))]
        {
            let flags: (bool, bool) = sqlx::query_as(
                "SELECT hidden,read FROM mission_report_recipients WHERE report=$1 AND recipient=$2"
            ).bind(report).bind(recipient.0).fetch_one(&pool).await.unwrap();
            assert_eq!(flags, expected_flags);
        }
        let actual: (i64, i64, bool) = sqlx::query_as("SELECT
            (SELECT hidden_through_sequence FROM conversation_player_state WHERE conversation=$2 AND player=$1 AND last_read_sequence=1),
            (SELECT count(*) FROM alliance_circular_recipients WHERE circular=ANY($3) AND player=$1 AND hidden_at IS NOT NULL),
            (SELECT archived_at IS NOT NULL FROM press_notices WHERE id=$4)")
            .bind(a.player.0).bind(conversation).bind(&circulars).bind(notice).fetch_one(&pool).await.unwrap();
        assert_eq!(
            actual,
            (i64::from(hidden), if hidden { 32 } else { 0 }, hidden)
        );
        assert_eq!(revision().await.unwrap(), read_revision + moves);
    }
    let sizes: Vec<i64> =
        sqlx::query_scalar("SELECT rows_changed FROM inbox_test_updates WHERE rows_changed>0")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        sizes,
        [32, 32, 32],
        "one SQL update each for read, archive and restore"
    );

    // A star added after selection protects the entire batch.
    sqlx::query(
        "UPDATE mission_report_recipients SET starred=true WHERE report=$1 AND recipient=$2",
    )
    .bind(report)
    .bind(a.player.0)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        app.oneshot(folder_request(Uuid::new_v4(), "ArchiveInbox", &selected))
            .await
            .unwrap()
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(revision().await.unwrap(), read_revision + 2);
}
