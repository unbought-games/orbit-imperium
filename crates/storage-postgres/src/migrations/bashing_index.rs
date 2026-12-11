//! Online preparation for the retained combat journal. Building the expression
//! index scans old evidence, while servers from the previous release still append.
use sqlx::{PgConnection, PgPool};

pub(super) async fn validity(connection: &mut PgConnection) -> Result<Option<bool>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT indisvalid FROM pg_catalog.pg_index
         WHERE indexrelid=to_regclass('public.world_evidence_bashing_window')
           AND indrelid=to_regclass('public.world_evidence')",
    )
    .fetch_optional(connection)
    .await
}

pub(super) async fn prepare(pool: &PgPool) -> Result<(), sqlx::Error> {
    let mut connection = pool.acquire().await?;
    if validity(&mut connection).await? == Some(true) {
        return Ok(());
    }

    // This lock spans the separate autocommit utility statements. If the task
    // is cancelled, close the session instead of returning its lock to the pool.
    connection.close_on_drop();
    sqlx::query("SET client_connection_check_interval='1s'")
        .execute(&mut *connection)
        .await?;
    // A blocking SELECT pg_advisory_lock would keep an old snapshot while
    // waiting. The builder's final concurrent-index phase can wait for that
    // same snapshot, deadlocking the two starters. Wait outside PostgreSQL.
    while !sqlx::query_scalar::<_, bool>(
        "SELECT pg_try_advisory_lock(hashtextextended('orbit:world_evidence_bashing_window',0))",
    )
    .fetch_one(&mut *connection)
    .await?
    {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    match validity(&mut connection).await? {
        Some(true) => return connection.close().await,
        Some(false) => {
            // An interrupted CREATE INDEX CONCURRENTLY can leave an unusable
            // index with the correct name. IF NOT EXISTS would silently skip it.
            sqlx::query("DROP INDEX CONCURRENTLY public.world_evidence_bashing_window")
                .execute(&mut *connection)
                .await?;
        }
        None => {}
    }
    sqlx::query(include_str!("bashing_index.sql"))
        .execute(&mut *connection)
        .await?;
    connection.close().await
}
