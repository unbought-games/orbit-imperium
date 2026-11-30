use super::*;
use axum::http::StatusCode;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

async fn filed(press: &Press, production: Uuid, staff: Uuid, title: &str) -> Uuid {
    let turn: Uuid = sqlx::query_scalar(
        "INSERT INTO press_turns(production,staff,purpose,cause,available_at,finished)
        VALUES($1,$2,'report',$3,$4,true) RETURNING id",
    )
    .bind(production)
    .bind(staff)
    .bind(title)
    .bind(AT)
    .fetch_one(&press.pool)
    .await
    .unwrap();
    let mut copy = article(title, None);
    copy.byline = "Vera".into();
    sqlx::query_scalar("INSERT INTO press_filed_copy(turn_id,copy) VALUES($1,$2) RETURNING id")
        .bind(turn)
        .bind(json!(copy))
        .fetch_one(&press.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn firing_preserves_filed_identity_and_public_profiles_only_show_the_printed_personnel_notice()
 {
    let p = Press::new().await;
    let u = p.b.universe;
    p.store.press_schedule(u, AT).await.unwrap();
    let editor = p.store.press_claim(u, AT).await.unwrap().unwrap();
    let first = filed(&p, editor.production, p.vera, "First dispatch").await;
    let second = filed(&p, editor.production, p.vera, "Second dispatch").await;
    let public_reason = "The editor found that the dispatch misidentified the convoy.";
    let change=p.store.press_worker_tool(&editor,"replace","dismiss_staff",&json!({
        "staff":p.vera,"reason":"private personnel discussion","public_reason":public_reason,
        "replacement_byline":"Vera","replacement_persona":"private reporter instructions",
        "replacement_bio":"Vera covers fuel & salvage."
    }),AT).await.unwrap();
    let successor: Uuid = serde_json::from_value(change["successor"].clone()).unwrap();
    let third = filed(&p, editor.production, successor, "Replacement dispatch").await;
    let base = format!("/v1/public/universes/{u}/newspaper");
    let app = public_api(p.store.clone());
    let former_url = format!("{base}/authors/{}", p.vera);
    assert_eq!(
        public_get(&app, &former_url).await.1["author"]["dismissal_reason"],
        Value::Null
    );
    let selected = vec![third, second, first];
    sqlx::query("UPDATE press_production SET selection=$2 WHERE id=$1")
        .bind(editor.production)
        .bind(selected)
        .execute(&p.pool)
        .await
        .unwrap();
    assert!(p.store.press_emergency_print(u, NOON).await.unwrap());
    let issue_id: Uuid = sqlx::query_scalar("SELECT id FROM press_editions WHERE universe=$1")
        .bind(u.0)
        .fetch_one(&p.pool)
        .await
        .unwrap();
    let (status, issue) = public_get(&app, &format!("{base}/editions/{issue_id}")).await;
    assert_eq!(status, StatusCode::OK);
    let stories = issue["articles"].as_array().unwrap();
    assert_eq!(stories[0]["author_id"], json!(successor));
    assert_eq!(stories[1]["author_id"], json!(p.vera));
    assert_eq!(stories[2]["author_id"], json!(p.vera));
    assert_eq!(stories[0]["byline"], stories[1]["byline"]);
    let notice = &stories[3];
    assert!(notice["body"].as_str().unwrap().contains(public_reason));
    let outgoing = public_get(&app, &format!("{former_url}?limit=1")).await.1;
    assert_eq!(outgoing["author"]["article_count"], 2);
    assert_eq!(outgoing["author"]["dismissed_at"], AT);
    assert_eq!(outgoing["author"]["dismissal_reason"], public_reason);
    assert_eq!(outgoing["author"]["personnel_clipping"], notice["id"]);
    assert_eq!(outgoing["author"]["successor"]["id"], json!(successor));
    assert!(
        !outgoing
            .to_string()
            .contains("private personnel discussion")
    );
    let page_two = public_get(
        &app,
        &format!(
            "{former_url}?limit=1&before={}",
            outgoing["next_before"].as_str().unwrap()
        ),
    )
    .await
    .1;
    assert_eq!(page_two["next_before"], Value::Null);
    assert_ne!(outgoing["articles"][0]["id"], page_two["articles"][0]["id"]);
    let shared = app
        .clone()
        .oneshot(
            axum::http::Request::get(format!("/newspaper/{u}/authors/{successor}"))
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(shared.status(), StatusCode::OK);
    let html = String::from_utf8(
        shared
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("Vera covers fuel &amp; salvage."));
    assert!(!html.contains("private reporter instructions"));
    let incoming = public_get(&app, &format!("{base}/authors/{successor}"))
        .await
        .1;
    assert_eq!(incoming["author"]["predecessor"]["id"], json!(p.vera));
    assert_eq!(incoming["author"]["bio"], "Vera covers fuel & salvage.");
    assert!(
        !incoming
            .to_string()
            .contains("private reporter instructions")
    );
    assert_eq!(incoming["articles"][0]["id"], stories[0]["id"]);
    assert_eq!(
        public_get(
            &app,
            &format!("{former_url}?before={}", stories[0]["id"].as_str().unwrap())
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        public_get(
            &app,
            &former_url.replace(&u.to_string(), &Uuid::new_v4().to_string())
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        public_get(
            &public_api(p.store.clone().with_newspaper_enabled(false)),
            &former_url
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    // Directory pagination includes the dismissed predecessor and the house desk.
    let mut authors = Vec::new();
    let mut page = format!("{base}/authors?limit=2");
    loop {
        let (status, list) = public_get(&app, &page).await;
        assert_eq!(status, StatusCode::OK);
        authors.extend(
            list["authors"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a["id"].clone()),
        );
        if let Some(cursor) = list["next_before"].as_str() {
            page = format!("{base}/authors?limit=2&before={cursor}");
        } else {
            break;
        }
    }
    for id in [json!(p.vera), json!(successor), notice["author_id"].clone()] {
        assert_eq!(authors.iter().filter(|a| **a == id).count(), 1);
    }

    let tomorrow = NOON + PRESS_DAY_MS;
    p.store.press_schedule(u, tomorrow).await.unwrap();
    assert!(p.store.press_emergency_print(u, tomorrow).await.unwrap());
    let census:Uuid=sqlx::query_scalar("SELECT credited_house FROM press_records WHERE universe=$1 AND kind='Clipping' AND data #>> '{article,byline}'='The Census Desk'")
        .bind(u.0).fetch_one(&p.pool).await.unwrap();
    let profile = public_get(&app, &format!("{base}/authors/{census}"))
        .await
        .1;
    assert_eq!(profile["author"]["kind"], "desk");
    assert_eq!(profile["author"]["article_count"], 1);
    assert!(
        profile["author"]["bio"]
            .as_str()
            .unwrap()
            .contains("at noon")
    );
}
