use super::*;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn print(press: &Press, at: i64, copy: &[(&str, &str)]) -> PrintedEdition {
    let draft = EditionDraft {
        masthead: "The Record".into(),
        articles: copy
            .iter()
            .map(|(headline, label)| ArticleDraft {
                section: (*label).into(),
                ..article(headline, None)
            })
            .collect(),
        figures: vec![],
    };
    press
        .store
        .publish_press_edition(press.b.universe, press.b.epoch, at, draft)
        .await
        .unwrap()
}

#[tokio::test]
async fn section_archive_paginates_only_matching_printed_stories_in_the_requested_universe() {
    let p = Press::new().await;
    let other = Press::new().await;
    let old = print(&p, NOON, &[("Older dispatch", " DIPLOMACY & TRADE ")]).await;
    let latest = print(
        &p,
        NOON + PRESS_DAY_MS,
        &[
            ("A treaty", "Diplomacy & Trade"),
            ("The other perspective", "Diplomacy & Trade"),
            ("Mine output", "Trade"),
        ],
    )
    .await;
    let foreign = print(&other, NOON, &[("Elsewhere", "Diplomacy & Trade")]).await;
    let private = Uuid::new_v4();
    sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES ($1,$2,$3,'Story',$4,$5)")
        .bind(private).bind(p.b.universe.0).bind(p.b.epoch.0).bind(NOON)
        .bind(json!({"article":{"edition":old.summary.id,"section":"Diplomacy & Trade","headline":"Unpublished lead"}}))
        .execute(&p.pool).await.unwrap();

    let u = p.b.universe;
    let app = public_api(p.store.clone());
    let base = format!(
        "/v1/public/universes/{u}/newspaper/sections/articles?section=%20diplomacy%20%26%20trade%20"
    );
    let key = format!("{base}&limit=1");
    let mut siblings = [&latest.articles[0], &latest.articles[1]];
    siblings.sort_by_key(|story| std::cmp::Reverse(story.id));
    let mut page = key.clone();
    for (i, (story, issue)) in [
        (siblings[0], &latest),
        (siblings[1], &latest),
        (&old.articles[0], &old),
    ]
    .into_iter()
    .enumerate()
    {
        let (status, result) = public_get(&app, &page).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            result["items"],
            json!([{
                "id":story.id, "edition":issue.summary.id, "edition_number":issue.summary.number,
                "published_at":issue.summary.published_at, "section":story.section, "byline":"Pip",
                "headline":story.headline
            }])
        );
        if i < 2 {
            assert_eq!(result["next_before"], json!(story.id));
            page = format!("{key}&before={}", story.id);
        } else {
            assert!(result["next_before"].is_null());
        }
    }
    for cursor in [latest.articles[2].id, foreign.articles[0].id, private] {
        assert_eq!(
            public_get(&app, &format!("{key}&before={cursor}")).await.0,
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(
        public_get(&app, &format!("{base}&limit=0")).await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        public_get(
            &public_api(p.store.clone().with_newspaper_enabled(false)),
            &key
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    let page = app
        .oneshot(
            Request::get(format!(
                "/newspaper/{u}/sections?name=Diplomacy%20%26%20Trade"
            ))
            .body(axum::body::Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(page.status(), StatusCode::OK);
    let html = String::from_utf8(
        page.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(html.contains("<title>Diplomacy &amp; Trade · Newspaper</title>"));
}
