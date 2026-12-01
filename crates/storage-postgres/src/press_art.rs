use crate::{PgStore, db_error};
use orbit_application::{PressImage, PublicPressView, StoreError, UniverseId};
use uuid::Uuid;

pub struct PressArtJob {
    pub universe: UniverseId,
    pub edition: Uuid,
    pub clipping: Uuid,
    pub token: Uuid,
    pub asset_key: Option<String>,
}

impl PgStore {
    pub async fn claim_press_art(&self) -> Result<Option<PressArtJob>, StoreError> {
        if !self.newspaper_enabled {
            return Ok(None);
        }
        let token = Uuid::new_v4();
        let claimed: Option<(Uuid, Uuid, Uuid, Option<String>)> = sqlx::query_as(
            "WITH candidate AS (
                SELECT j.edition,e.universe FROM press_illustrations j
                JOIN press_editions e ON e.id=j.edition
                JOIN universes u ON u.id=e.universe AND u.epoch=e.epoch
                WHERE j.asset_key IS NULL AND j.attempts < 3 AND j.available_at <= now()
                ORDER BY j.available_at,j.edition LIMIT 1 FOR UPDATE OF j SKIP LOCKED
            ) UPDATE press_illustrations j
            SET lease_token=$1, available_at=now()+interval '15 minutes', attempts=attempts+1
            FROM candidate c WHERE c.edition=j.edition
            RETURNING c.universe,j.edition,j.clipping,j.image_key",
        )
        .bind(token)
        .fetch_optional(self.worker_pool()?)
        .await
        .map_err(db_error)?;
        Ok(
            claimed.map(|(u, edition, clipping, asset_key)| PressArtJob {
                universe: UniverseId(u),
                edition,
                clipping,
                token,
                asset_key,
            }),
        )
    }

    pub async fn save_press_art_image(
        &self,
        job: &PressArtJob,
        asset_key: &str,
    ) -> Result<(), StoreError> {
        let result = sqlx::query(
            "UPDATE press_illustrations SET image_key=$3
            WHERE edition=$1 AND lease_token=$2 AND asset_key IS NULL
            AND (image_key IS NULL OR image_key=$3) AND available_at>now()",
        )
        .bind(job.edition)
        .bind(job.token)
        .bind(asset_key)
        .execute(self.worker_pool()?)
        .await
        .map_err(db_error)?;
        if result.rows_affected() == 0 {
            return Err(StoreError::StaleClaim);
        }
        Ok(())
    }

    pub async fn finish_press_art(
        &self,
        job: &PressArtJob,
        asset_key: &str,
        alt: &str,
        caption: &str,
    ) -> Result<(), StoreError> {
        if alt.trim().is_empty()
            || caption.trim().is_empty()
            || alt.chars().count() > 500
            || caption.chars().count() > 1000
        {
            return Err(StoreError::Conflict);
        }
        let result = sqlx::query(
            "UPDATE press_illustrations SET asset_key=$3,alt=$4,caption=$5,lease_token=NULL,last_failure=NULL
             WHERE edition=$1 AND lease_token=$2 AND asset_key IS NULL AND image_key=$3 AND available_at>now()")
            .bind(job.edition).bind(job.token).bind(asset_key).bind(alt).bind(caption)
            .execute(self.worker_pool()?).await.map_err(db_error)?;
        if result.rows_affected() == 0 {
            return Err(StoreError::StaleClaim);
        }
        Ok(())
    }

    pub async fn fail_press_art(&self, job: &PressArtJob, code: &str) -> Result<(), StoreError> {
        let result = sqlx::query(
            "UPDATE press_illustrations SET lease_token=NULL,last_failure=left($3,120),
             available_at=now()+make_interval(mins=>5*attempts)
             WHERE edition=$1 AND lease_token=$2 AND asset_key IS NULL",
        )
        .bind(job.edition)
        .bind(job.token)
        .bind(code)
        .execute(self.worker_pool()?)
        .await
        .map_err(db_error)?;
        if result.rows_affected() == 0 {
            return Err(StoreError::StaleClaim);
        }
        Ok(())
    }

    pub(crate) async fn add_press_illustration(
        &self,
        universe: UniverseId,
        view: &mut PublicPressView,
    ) -> Result<(), StoreError> {
        let article = match view {
            PublicPressView::Edition(edition) => edition.articles.first_mut(),
            PublicPressView::Clipping(article) => Some(article),
            _ => None,
        };
        if let Some(article) = article {
            let metadata:Option<(String,String)>=sqlx::query_as(
                "SELECT j.alt,j.caption FROM press_illustrations j JOIN press_editions e ON e.id=j.edition
                 WHERE e.universe=$1 AND j.clipping=$2 AND j.asset_key IS NOT NULL")
                .bind(universe.0).bind(article.id).fetch_optional(self.read_pool()?).await.map_err(db_error)?;
            if let Some((alt, caption)) = metadata {
                article.image = Some(PressImage {
                    src: format!(
                        "/v1/public/universes/{universe}/newspaper/art/{}",
                        article.id
                    ),
                    alt,
                    caption,
                });
            }
        }
        Ok(())
    }

    pub(crate) async fn press_art_object(
        &self,
        u: UniverseId,
        clipping: Uuid,
    ) -> Result<String, StoreError> {
        sqlx::query_scalar(
            "SELECT j.asset_key FROM press_illustrations j JOIN press_editions e ON e.id=j.edition
            WHERE e.universe=$1 AND j.clipping=$2 AND j.asset_key IS NOT NULL",
        )
        .bind(u.0)
        .bind(clipping)
        .fetch_optional(self.read_pool()?)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::NotFound)
    }
}
