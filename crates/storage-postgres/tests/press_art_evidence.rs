//! The art desk may open only the printed assignment and the immutable sources
//! the clipping actually cites. Credited staff voice stays in the private brief.
#![cfg(feature = "test-support")]
use orbit_application::*;
use orbit_storage_postgres::PgStore;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

#[tokio::test]
async fn printed_art_assignment_uses_only_its_citations_and_credited_voice() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let db = PgPool::connect(&url).await.unwrap();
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
            &["test-password-one".into(), "test-password-two".into()],
        )
        .await
        .unwrap();
    let epoch: Uuid = sqlx::query_scalar("SELECT epoch FROM universes WHERE id=$1")
        .bind(u.0)
        .fetch_one(&db)
        .await
        .unwrap();
    let staff:Uuid=sqlx::query_scalar("INSERT INTO press_staff(universe,epoch,desk,byline,persona,hired_at) VALUES($1,$2,'salvage','Vera','Test-private voice',0) RETURNING id")
        .bind(u.0).bind(epoch).fetch_one(&db).await.unwrap();
    let insert = |key| {
        let facts = json!({"coordinates":{"galaxy":1,"system":3,"position":5},"after":{"metal":key,"crystal":"0","deuterium":"0"}});
        sqlx::query_scalar::<_,Uuid>("INSERT INTO press_observations(universe,epoch,source_key,kind,source,observed_at,recorded_at,facts) VALUES($1,$2,$3,'debris_appeared','Galaxy',0,0,$4) RETURNING id")
            .bind(u.0).bind(epoch).bind(key).bind(facts).fetch_one(&db)
    };
    let source = insert("125000").await.unwrap();
    insert("7373737").await.unwrap();
    // No live equipment is required to reopen a signed source's immutable reference.
    let source_account = Uuid::new_v4();
    let artifact = Uuid::new_v4();
    let tip = Uuid::new_v4();
    let data = json!({"body":"Four recyclers recovered salvage.","attribution":"Signed","author":{"name":"Rook"}});
    sqlx::query(
        "INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES($1,$2,$3,'Tip',0,$4)",
    )
    .bind(tip)
    .bind(u.0)
    .bind(epoch)
    .bind(data)
    .execute(&db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO press_shared_ship_appearances(source,ship,role,quantity,source_account,artifact,variant) VALUES($1,'Recycler','Attacker',4,$2,$3,1)")
        .bind(tip).bind(source_account).bind(artifact).execute(&db).await.unwrap();
    let article = ArticleDraft {
        author_id: Some(staff),
        byline: "Vera".into(),
        section: "Salvage".into(),
        headline: "Recyclers prepare".into(),
        dek: String::new(),
        body: "Salvage crews assemble.".into(),
        image: None,
        corrects: None,
        quotes: vec![],
        sources: vec![
            SourceRef {
                kind: "Observation".into(),
                id: source,
            },
            SourceRef {
                kind: "Tip".into(),
                id: tip,
            },
        ],
    };
    let mut second = article.clone();
    second.sources.clear();
    let printed = store
        .publish_press_edition(
            u,
            Epoch(epoch),
            43_200_000,
            EditionDraft {
                masthead: "The Record".into(),
                figures: vec![],
                articles: vec![article, second],
            },
        )
        .await
        .unwrap();
    let e = printed.summary.id;
    let c = printed.articles[0].id;
    assert!(matches!(
        store.press_art_brief(u, e, printed.articles[1].id).await,
        Err(StoreError::NotFound)
    ));
    assert!(matches!(
        store
            .press_art_brief(UniverseId(Uuid::new_v4()), e, c)
            .await,
        Err(StoreError::NotFound)
    ));
    let brief = store.press_art_brief(u, e, c).await.unwrap();
    assert_eq!(brief.byline, "Vera");
    assert_eq!(brief.persona, "Test-private voice");
    let public = serde_json::to_value(&brief).unwrap();
    assert!(public.to_string().contains("125000 metal"));
    assert!(!public.to_string().contains("7373737"));
    assert!(!public.to_string().contains("Test-private voice"));
    assert!(
        public["references"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["label"] == "medium debris field")
    );
    assert_eq!(brief.desk, "salvage");
    let livery = &brief.references[0];
    assert_eq!(livery.label, "Rook’s Recycler livery");
    assert!(livery.provenance.contains("4 attacking Recycler"));
    assert!(!public.to_string().contains(&source_account.to_string()));
    let directory = std::env::temp_dir().join(format!("press-art-citation-{tip}"));
    let assets = orbit_storage_assets::AssetConfig::Files {
        directory: directory.to_string_lossy().into_owned(),
    }
    .connect()
    .await
    .unwrap();
    let key = format!("ship-appearances/{source_account}/{artifact}/1");
    let mut pixels = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(8, 8, image::Rgba([24, 132, 75, 255]))
        .write_to(&mut pixels, image::ImageFormat::Png)
        .unwrap();
    assets
        .create_immutable(&key, pixels.into_inner(), 1024)
        .await
        .unwrap();
    let raster = livery
        .load(&directory, Some(assets.as_ref()))
        .await
        .unwrap();
    assert_eq!(raster.mime_type, "image/png");
    assert_eq!(
        image::load_from_memory(&raster.bytes)
            .unwrap()
            .to_rgba8()
            .get_pixel(0, 0)
            .0,
        [24, 132, 75, 255]
    );
    std::fs::remove_dir_all(directory).unwrap();
    let response = store
        .press_public(u, PublicPressQuery::Clipping(c))
        .await
        .unwrap();
    let body: Value = serde_json::to_value(response).unwrap();
    assert!(!body.to_string().contains("Test-private voice"));
}
