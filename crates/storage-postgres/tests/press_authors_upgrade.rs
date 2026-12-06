//! Upgrade fixture for byline collisions, an original edition without credits,
//! and legacy workers finishing a production after a rolling migration.
#![cfg(feature = "test-support")]
use orbit_application::*;
use orbit_storage_postgres::PgStore;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const NOON: i64 = 43_200_000;
async fn legacy_issue(
    pool: &PgPool,
    u: Uuid,
    e: Uuid,
    at: i64,
    staff: [Uuid; 2],
    published: bool,
) -> (Uuid, Vec<Uuid>, Value) {
    let production:Uuid=sqlx::query_scalar("INSERT INTO press_production(universe,epoch,deadline,published) VALUES($1,$2,$3,$4) RETURNING id").bind(u).bind(e).bind(at).bind(published).fetch_one(pool).await.unwrap();
    let ed = Uuid::new_v4();
    let mut copies = Vec::new();
    let mut ids = Vec::new();
    let mut articles = Vec::new();
    // Both reporters filed identical visible text. Only the editor's selection
    // and the original turn IDs can distinguish the two credits.
    for (i, writer) in staff.iter().enumerate() {
        let turn:Uuid=sqlx::query_scalar("INSERT INTO press_turns(production,staff,purpose,cause,available_at,finished) VALUES($1,$2,'report',$3,0,true) RETURNING id")
            .bind(production).bind(writer).bind(format!("report-{i}")).fetch_one(pool).await.unwrap();
        let copy = json!({"byline":"The same byline","headline":"Identical headline","body":"Identical text.","section":"Reporting","dek":"","image":null,"corrects":null});
        let id: Uuid = sqlx::query_scalar(
            // This is the deployed pre-autonomy writer's exact conflict
            // target. It must keep working while old and new workers overlap.
            "INSERT INTO press_filed_copy(turn_id,copy) VALUES($1,$2)
                ON CONFLICT(turn_id) DO UPDATE SET copy=excluded.copy RETURNING id",
        )
        .bind(turn)
        .bind(&copy)
        .fetch_one(pool)
        .await
        .unwrap();
        copies.push(id);
        let clip = Uuid::new_v4();
        let mut article = copy;
        article["id"] = json!(clip);
        article["edition"] = json!(ed);
        sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES($1,$2,$3,'Clipping',$4,$5)")
            .bind(clip).bind(u).bind(e).bind(at).bind(json!({"article":article,"sources":[],"quotes":[]})).execute(pool).await.unwrap();
        ids.push(clip);
        articles.push(article);
    }
    copies.reverse();
    sqlx::query("UPDATE press_production SET selection=$2 WHERE id=$1")
        .bind(production)
        .bind(copies)
        .execute(pool)
        .await
        .unwrap();
    let data = json!({"id":ed,"number":at/NOON,"published_at":at,"masthead":"The Record","headline":"Identical headline","ads":[],"figures":[],"articles":articles});
    sqlx::query("INSERT INTO press_editions(id,universe,epoch,closes_at,number,edition) VALUES($1,$2,$3,$4,$5,$6)")
        .bind(ed).bind(u).bind(e).bind(at).bind(at/NOON).bind(&data).execute(pool).await.unwrap();
    (production, ids, data)
}
#[tokio::test]
async fn old_editions_and_overlapping_legacy_publications_recover_actual_filing_ids_without_rewriting_print()
 {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url)
        .await
        .unwrap()
        .with_newspaper_enabled(true);
    let pool = PgPool::connect(&url).await.unwrap();
    let older = sqlx::migrate::Migrator {
        migrations: sqlx::migrate!("./migrations")
            .iter()
            .filter(|m| m.version < 67)
            .cloned()
            .collect::<Vec<_>>()
            .into(),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    store.migrate_with_for_test(&older).await.unwrap();
    let u = Uuid::new_v4();
    let e = Uuid::new_v4();
    sqlx::query("INSERT INTO rulesets VALUES('press-author-upgrade','test','{}')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO universes(id,epoch,development,speed,started_at,profile_hash,name) VALUES($1,$2,true,1,0,'press-author-upgrade','Archive')").bind(u).bind(e).execute(&pool).await.unwrap();
    let a:Uuid=sqlx::query_scalar("INSERT INTO press_staff(universe,epoch,desk,byline,persona,hired_at,dismissed_at) VALUES($1,$2,'salvage','The same byline','private A',0,1) RETURNING id").bind(u).bind(e).fetch_one(&pool).await.unwrap();
    let b:Uuid=sqlx::query_scalar("INSERT INTO press_staff(universe,epoch,desk,byline,persona,hired_at) VALUES($1,$2,'salvage','The same byline','private B',1) RETURNING id").bind(u).bind(e).fetch_one(&pool).await.unwrap();
    let (_, first_ids, snapshot) = legacy_issue(&pool, u, e, NOON, [a, b], true).await;
    store.migrate().await.unwrap();
    let persisted: Value =
        sqlx::query_scalar("SELECT edition FROM press_editions WHERE universe=$1")
            .bind(u)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(persisted, snapshot);
    let ed = serde_json::from_value(snapshot["id"].clone()).unwrap();
    let PublicPressView::Edition(edition) = store
        .press_public(UniverseId(u), PublicPressQuery::Edition(ed))
        .await
        .unwrap()
    else {
        panic!("expected edition")
    };
    assert_eq!(
        edition
            .articles
            .iter()
            .map(|a| a.author_id)
            .collect::<Vec<_>>(),
        [Some(b), Some(a)]
    );
    let (next, rolling_ids, _) =
        legacy_issue(&pool, u, e, NOON + PRESS_DAY_MS, [a, b], false).await;
    sqlx::query("UPDATE press_production SET published=true WHERE id=$1")
        .bind(next)
        .execute(&pool)
        .await
        .unwrap();
    for (ids, writer) in [
        ([first_ids[0], rolling_ids[0]], b),
        ([first_ids[1], rolling_ids[1]], a),
    ] {
        let PublicPressView::Author(profile) = store
            .press_public(
                UniverseId(u),
                PublicPressQuery::Author {
                    id: writer,
                    before: None,
                    limit: 10,
                },
            )
            .await
            .unwrap()
        else {
            panic!("expected profile")
        };
        assert_eq!(
            profile.articles.iter().map(|r| r.id).collect::<Vec<_>>(),
            [ids[1], ids[0]]
        );
        for clip in ids {
            let PublicPressView::Clipping(c) = store
                .press_public(UniverseId(u), PublicPressQuery::Clipping(clip))
                .await
                .unwrap()
            else {
                panic!("expected clipping")
            };
            assert_eq!(c.author_id, Some(writer));
        }
    }
}
