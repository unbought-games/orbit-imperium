use super::*;
use serde_json::json;

/// Public-facing campaign copy that has already been revealed by gameplay.
/// A campaign integrates this method in the transaction that releases that same
/// copy universe-wide. Private objectives and per-player reveals do not use it.
pub struct PublicCampaignReveal<'a> {
    pub publication: Uuid,
    pub revealed_at: i64,
    pub title: &'a str,
    pub text: &'a str,
}

impl PgStore {
    pub async fn record_public_campaign_reveal(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        u: UniverseId,
        e: Epoch,
        reveal: PublicCampaignReveal<'_>,
    ) -> Result<(), StoreError> {
        if !self.newspaper_enabled {
            return Ok(());
        }
        let now = crate::ordering::now(tx).await?;
        if !(0..=now).contains(&reveal.revealed_at)
            || reveal.title.trim().is_empty()
            || reveal.title.len() > 256
            || reveal.text.trim().is_empty()
            || reveal.text.len() > 16_384
        {
            return Err(StoreError::Conflict);
        }
        let epoch: Option<Uuid> =
            sqlx::query_scalar("SELECT epoch FROM universes WHERE id=$1 FOR SHARE")
                .bind(u.0)
                .fetch_optional(&mut **tx)
                .await
                .map_err(db_error)?;
        if epoch != Some(e.0) {
            return Err(StoreError::EpochChanged);
        }
        let key = format!("public-reveal:{}", reveal.publication);
        let facts = json!({"title":reveal.title,"text":reveal.text});
        let saved=sqlx::query("INSERT INTO press_observations(universe,epoch,source_key,kind,source,observed_at,recorded_at,facts)
            VALUES($1,$2,$3,'campaign_reveal','Public campaign publication',$4,$5,$6)
            ON CONFLICT(universe,epoch,source_key) DO NOTHING")
            .bind(u.0).bind(e.0).bind(&key).bind(reveal.revealed_at).bind(now).bind(&facts)
            .execute(&mut **tx).await.map_err(db_error)?;
        if saved.rows_affected() == 0 {
            let same:bool=sqlx::query_scalar("SELECT observed_at=$4 AND facts=$5 FROM press_observations WHERE universe=$1 AND epoch=$2 AND source_key=$3")
                .bind(u.0).bind(e.0).bind(key).bind(reveal.revealed_at).bind(facts).fetch_one(&mut **tx).await.map_err(db_error)?;
            if !same {
                return Err(StoreError::Conflict);
            }
        }
        Ok(())
    }
}
