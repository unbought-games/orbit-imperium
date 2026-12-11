//! Replay the online upgrade with a live writer, then cancel it at PostgreSQL's
//! first writer barrier, where its incomplete index is already visible.
use super::fresh;
use sqlx::{PgPool, migrate::Migrator};
use uuid::Uuid;

async fn index_state(pool: &PgPool) -> (i64, bool) {
    sqlx::query_as(
        "SELECT indexrelid::bigint,indisvalid FROM pg_index
         WHERE indexrelid=to_regclass('public.world_evidence_bashing_window')",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn bashing_index_upgrade_keeps_writes_open_and_recovers_an_interrupted_build() {
    let (store, pool) = fresh().await;
    let previous = Migrator {
        migrations: sqlx::migrate!("./migrations")
            .iter()
            .take_while(|m| m.version < 86)
            .cloned()
            .collect::<Vec<_>>()
            .into(),
        ..Migrator::DEFAULT
    };
    store.migrate_with_for_test(&previous).await.unwrap();
    let universe = Uuid::new_v4();
    let target = Uuid::new_v4();
    sqlx::query("INSERT INTO rulesets VALUES ('prior','fixture','{}')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO universes(id,epoch,development,speed,started_at,profile_hash,name)
        VALUES ($1,gen_random_uuid(),true,1,0,'prior','Previous release')",
    )
    .bind(universe)
    .execute(&pool)
    .await
    .unwrap();
    let append = |at: i64| {
        sqlx::query(
            "INSERT INTO world_evidence(universe,input,deltas,audits)
            VALUES ($1,gen_random_uuid(),'[]',$2)",
        )
        .bind(universe)
        .bind(serde_json::json!([{"kind":"AttackEvidence","target_body":target,"at_ms":at}]))
    };
    append(100).execute(&pool).await.unwrap();

    let mut gate = pool.begin().await.unwrap();
    append(200).execute(&mut *gate).await.unwrap();
    let first = store.clone();
    let builder = tokio::spawn(async move { first.migrate().await });
    let builder_pid = writer_barrier(&pool).await;
    let (interrupted_oid, valid) = index_state(&pool).await;
    assert!(!valid);
    assert!(store.check_universe_config_schema().await.is_err());

    // An independent writer can commit while the migration waits for the first writer.
    let mut writer = pool.begin().await.unwrap();
    sqlx::query("SET LOCAL lock_timeout='1s'")
        .execute(&mut *writer)
        .await
        .unwrap();
    append(300).execute(&mut *writer).await.unwrap();
    writer.commit().await.unwrap();
    let cancelled: bool = sqlx::query_scalar("SELECT pg_cancel_backend($1)")
        .bind(builder_pid)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(cancelled);
    assert!(
        builder
            .await
            .unwrap()
            .unwrap_err()
            .to_string()
            .contains("bashing contact index preparation failed")
    );
    assert_eq!(index_state(&pool).await, (interrupted_oid, false));
    gate.commit().await.unwrap();

    let (a, b) = tokio::join!(store.migrate(), store.migrate());
    a.unwrap();
    b.unwrap();
    let (ready_oid, valid) = index_state(&pool).await;
    assert!(valid);
    assert_ne!(ready_oid, interrupted_oid);
    store.check_universe_config_schema().await.unwrap();
    store.migrate().await.unwrap();
    assert_eq!(index_state(&pool).await, (ready_oid, true));

    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SET LOCAL enable_seqscan=off")
        .execute(&mut *tx)
        .await
        .unwrap();
    let hits = "SELECT (first_qualifying_attack(audits)->>'at_ms')::bigint FROM world_evidence
        WHERE universe=$1 AND first_qualifying_attack(audits) IS NOT NULL
        AND (first_qualifying_attack(audits)->>'target_body')::uuid=$2
        AND (first_qualifying_attack(audits)->>'at_ms')::bigint BETWEEN 1 AND 300 ORDER BY 1";
    let plan: serde_json::Value = sqlx::query_scalar(&format!("EXPLAIN (FORMAT JSON) {hits}"))
        .bind(universe)
        .bind(target)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    assert!(
        plan.to_string().contains("world_evidence_bashing_window"),
        "{plan}"
    );
    let times: Vec<i64> = sqlx::query_scalar(hits)
        .bind(universe)
        .bind(target)
        .fetch_all(&mut *tx)
        .await
        .unwrap();
    assert_eq!(times, [100, 200, 300]);
}

async fn writer_barrier(pool: &PgPool) -> i32 {
    wait_for_backend(
        pool,
        "SELECT pid FROM pg_stat_progress_create_index
        WHERE relid='world_evidence'::regclass AND command='CREATE INDEX CONCURRENTLY'
          AND phase='waiting for writers before build'",
    )
    .await
}

async fn wait_for_backend(pool: &PgPool, query: &str) -> i32 {
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            if let Some(pid) = sqlx::query_scalar(query)
                .fetch_optional(pool)
                .await
                .unwrap()
            {
                return pid;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("did not observe PostgreSQL barrier: {query}"))
}

#[tokio::test]
async fn overlapping_bashing_index_starters_do_not_hold_snapshots_while_waiting() {
    let (store, pool) = fresh().await;
    store.migrate().await.unwrap();
    sqlx::query("DROP INDEX public.world_evidence_bashing_window")
        .execute(&pool)
        .await
        .unwrap();
    let mut gate = pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE public.world_evidence IN ROW EXCLUSIVE MODE")
        .execute(&mut *gate)
        .await
        .unwrap();

    let first = store.clone();
    let first = tokio::spawn(async move { first.migrate().await });
    writer_barrier(&pool).await;
    let second = tokio::spawn(async move { store.migrate().await });
    // The first starter holds the build lock. Wait until the second actually
    // attempted that lock before allowing the builder into snapshot validation.
    wait_for_backend(&pool, "SELECT pid FROM pg_stat_activity WHERE datname=current_database()
        AND pid<>pg_backend_pid() AND query LIKE 'SELECT pg%advisory_lock(hashtextextended(''orbit:world_evidence_bashing_window''%'").await;
    gate.commit().await.unwrap();
    first.await.unwrap().unwrap();
    second.await.unwrap().unwrap();
    assert!(index_state(&pool).await.1);
}
