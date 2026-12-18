use serde_json::json;
pub async fn publish(pool: &sqlx::PgPool) {
    sqlx::query("INSERT INTO s001_keel_publication SELECT universe,epoch,planet,bill,$1,repeat('a',64),preview_at FROM s001_keel")
        .bind(json!({"emergency":5,"seaworthy":45,"route":10,"shielding":10,"fuel":10,"defended":5,"bell":10,"relay":-4})).execute(pool).await.unwrap();
}
