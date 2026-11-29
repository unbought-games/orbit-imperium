use crate::*;

impl PgStore {
    pub fn with_native_session_idle_seconds(mut self, seconds: u32) -> Self {
        self.native_session_idle_seconds = seconds;
        self
    }

    pub(crate) async fn activate_native_session(
        &self,
        code_digest: &str,
        challenge: &str,
        bearer_digest: &str,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin_tx(self.admission_pool()?).await?;
        // Lock parent first, matching the deletion order for logout. Recheck
        // both the PKCE binding and the deadline inside the same transaction.
        let digest: String = sqlx::query_scalar(
            "SELECT s.digest FROM sessions s JOIN native_player_sessions n USING(digest)
             WHERE n.code_digest=$1 AND n.code_challenge=$2
             AND s.expires_at>floor(extract(epoch FROM clock_timestamp())*1000)::bigint
             FOR UPDATE OF s",
        )
        .bind(code_digest)
        .bind(challenge)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::NotFound)?;
        let result = sqlx::query(
            "UPDATE native_player_sessions SET bearer_digest=$3,code_digest=NULL,code_challenge=NULL
             WHERE digest=$1 AND code_digest=$2",
        ).bind(&digest).bind(code_digest).bind(bearer_digest)
            .execute(&mut *tx).await.map_err(db_error)?;
        if result.rows_affected() != 1 {
            return Err(StoreError::NotFound);
        }
        let result = sqlx::query(
            "UPDATE sessions SET expires_at=floor(extract(epoch FROM clock_timestamp())*1000)::bigint+$2
             WHERE digest=$1 AND expires_at>floor(extract(epoch FROM clock_timestamp())*1000)::bigint",
        ).bind(&digest).bind(i64::from(self.native_session_idle_seconds)*1000)
            .execute(&mut *tx).await.map_err(db_error)?;
        if result.rows_affected() != 1 {
            return Err(StoreError::NotFound);
        }
        tx.commit().await.map_err(db_error)
    }
}
