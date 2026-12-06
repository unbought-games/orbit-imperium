//! The paper remains readable during an image failure. Only the current
//! lease holder can expose art for the published lead, within its universe.
#![cfg(feature = "test-support")]
use orbit_application::{
    ArticleDraft, EditionDraft, Epoch, GameStore, PublicPressQuery, PublicPressView, StoreError,
    UniverseId,
};
use orbit_storage_postgres::PgStore;
use uuid::Uuid;

#[tokio::test]
async fn competing_art_desks_publish_one_authorized_image_without_changing_printed_copy() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let db = sqlx::PgPool::connect(&url).await.unwrap();
    let store = PgStore::connect(&url)
        .await
        .unwrap()
        .with_newspaper_enabled(true);
    store.migrate().await.unwrap();
    let universe = UniverseId(Uuid::new_v4());
    store
        .seed(
            universe,
            0,
            10,
            &["orbit-password-one".into(), "orbit-password-two".into()],
        )
        .await
        .unwrap();
    let epoch = Epoch(
        sqlx::query_scalar("SELECT epoch FROM universes WHERE id=$1")
            .bind(universe.0)
            .fetch_one(&db)
            .await
            .unwrap(),
    );
    let original = store
        .publish_press_edition(
            universe,
            epoch,
            43_200_000,
            EditionDraft {
                masthead: "The Record".into(),
                figures: vec![],
                articles: vec![ArticleDraft {
                    author_id: None,
                    byline: "The Census Desk".into(),
                    section: "Census".into(),
                    headline: "Two empires counted".into(),
                    dek: String::new(),
                    body: "The count reached two.".into(),
                    image: None,
                    corrects: None,
                    sources: vec![],
                    quotes: vec![],
                }],
            },
        )
        .await
        .unwrap();
    let clipping = original.articles[0].id;
    let (one, two) = tokio::join!(store.claim_press_art(), store.claim_press_art());
    let jobs: Vec<_> = [one.unwrap(), two.unwrap()].into_iter().flatten().collect();
    assert_eq!(jobs.len(), 1);
    let job = &jobs[0];
    assert_eq!(job.clipping, clipping);
    assert!(matches!(
        store.press_art_object_key(universe, clipping).await,
        Err(StoreError::NotFound)
    ));
    let key = format!("press/illustrations/{}.webp", "a".repeat(64));
    store.save_press_art_image(job, &key).await.unwrap();
    store
        .fail_press_art(job, "test_provider_unavailable")
        .await
        .unwrap();
    assert!(store.claim_press_art().await.unwrap().is_none());
    sqlx::query("UPDATE press_illustrations SET available_at=now(),attempts=3 WHERE edition=$1")
        .bind(job.edition)
        .execute(&db)
        .await
        .unwrap();
    let next = store.claim_press_art().await.unwrap().unwrap();
    assert_eq!(next.asset_key.as_deref(), Some(key.as_str()));
    assert!(matches!(
        store.finish_press_art(job, &key, "Stale", "Stale").await,
        Err(StoreError::StaleClaim)
    ));
    store
        .finish_press_art(
            &next,
            &key,
            "Two planets",
            "The census office would like everyone to stop moving.",
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .press_art_object_key(universe, clipping)
            .await
            .unwrap(),
        key
    );
    assert!(matches!(
        store
            .press_art_object_key(UniverseId(Uuid::new_v4()), clipping)
            .await,
        Err(StoreError::NotFound)
    ));
    let PublicPressView::Edition(rendered) = store
        .press_public(universe, PublicPressQuery::Edition(job.edition))
        .await
        .unwrap()
    else {
        panic!("expected edition")
    };
    let PublicPressView::Clipping(article) = store
        .press_public(universe, PublicPressQuery::Clipping(clipping))
        .await
        .unwrap()
    else {
        panic!("expected clipping")
    };
    assert_eq!(article.body, original.articles[0].body);
    let image = article.image.unwrap();
    assert_eq!(
        image.src,
        format!("/v1/public/universes/{universe}/newspaper/art/{clipping}")
    );
    assert_eq!(rendered.articles[0].image.as_ref().unwrap().src, image.src);
    assert!(store.claim_press_art().await.unwrap().is_none());
}

#[tokio::test]
async fn editor_places_art_on_multiple_inside_stories_and_can_revise_a_finished_caption() {
    use orbit_storage_postgres::press_worker::{DAY_MS, NOON_MS};
    use serde_json::json;

    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url)
        .await
        .unwrap()
        .with_newspaper_enabled(true);
    store.migrate().await.unwrap();
    let u = UniverseId(Uuid::new_v4());
    let accounts = std::array::from_fn(|i| orbit_storage_postgres::MvpAccount {
        name: format!("press-art-{u}-{i}"),
        password: Uuid::new_v4().to_string(),
    });
    store
        .bootstrap_mvp_fleets(u, 0, &accounts, &[71; 32])
        .await
        .unwrap();
    let now = NOON_MS - 60_000;
    store.press_schedule(u, now).await.unwrap();
    let editor = store.press_claim(u, now).await.unwrap().unwrap();
    assert_eq!(editor.desk, "editor");

    let mut lineup = Vec::new();
    for (call, headline) in [
        ("lead", "Our front page"),
        ("inside", "Inside story"),
        ("back", "A long read"),
    ] {
        let long_body = "A fleet returned. ".repeat(300);
        let copy =
            json!({"headline":headline,"section":"News","body":long_body,"sources":[],"quotes":[]});
        let filed = store
            .press_worker_tool(&editor, call, "file_story", &copy, now)
            .await
            .unwrap();
        assert_eq!(
            filed,
            store
                .press_worker_tool(&editor, call, "file_story", &copy, now)
                .await
                .unwrap()
        );
        lineup.push(filed["filed"].clone());
    }
    let placement = json!({"articles":[lineup[1],lineup[2]]});
    store
        .press_worker_tool(
            &editor,
            "layout",
            "select_for_edition",
            &json!({"articles":lineup}),
            now,
        )
        .await
        .unwrap();
    store
        .press_worker_tool(&editor, "photos", "manage_art", &placement, now)
        .await
        .unwrap();
    assert!(store.press_close_due(u, NOON_MS).await.unwrap());

    let mut jobs = Vec::new();
    for _ in 0..2 {
        let job = store.claim_press_art().await.unwrap().unwrap();
        assert_eq!(job.universe, u);
        let key = format!("press/illustrations/{}.webp", "b".repeat(64));
        store.save_press_art_image(&job, &key).await.unwrap();
        store
            .finish_press_art(&job, &key, "A planet", "Its first caption")
            .await
            .unwrap();
        jobs.push(job);
    }
    let edition = jobs[0].edition;
    let PublicPressView::Edition(printed) = store
        .press_public(u, PublicPressQuery::Edition(edition))
        .await
        .unwrap()
    else {
        panic!("expected edition")
    };
    assert!(printed.articles[0].image.is_none());
    assert!(printed.articles[1].image.is_some());
    assert!(printed.articles[2].image.is_some());
    assert_ne!(jobs[0].clipping, jobs[1].clipping);

    let next = NOON_MS + DAY_MS - 60_000;
    store.press_schedule(u, next).await.unwrap();
    let editor = store.press_claim(u, next).await.unwrap().unwrap();
    let clipping = printed.articles[1].id;
    store
        .press_worker_tool(
            &editor,
            "caption",
            "manage_art",
            &json!({"clipping":clipping,"caption":"A revised caption"}),
            next,
        )
        .await
        .unwrap();
    let PublicPressView::Clipping(story) = store
        .press_public(u, PublicPressQuery::Clipping(clipping))
        .await
        .unwrap()
    else {
        panic!("expected clipping")
    };
    assert_eq!(story.image.unwrap().caption, "A revised caption");
    assert_eq!(story.body, printed.articles[1].body);
}
