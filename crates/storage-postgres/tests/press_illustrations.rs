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
    sqlx::query("UPDATE press_illustrations SET available_at=now() WHERE edition=$1")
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
