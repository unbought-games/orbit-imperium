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
        self.claim_art(false).await
    }
    pub async fn claim_newsroom_art(&self) -> Result<Option<PressArtJob>, StoreError> {
        self.claim_art(true).await
    }
    async fn claim_art(&self, live: bool) -> Result<Option<PressArtJob>, StoreError> {
        if !self.newspaper_enabled {
            return Ok(None);
        }
        let token = Uuid::new_v4();
        let claimed: Option<(Uuid, Uuid, Uuid, Option<String>)> = sqlx::query_as(
            "WITH candidate AS (
                SELECT j.clipping,e.universe FROM press_illustrations j
                JOIN press_editions e ON e.id=j.publication
                JOIN universes u ON u.id=e.universe AND u.epoch=e.epoch
                WHERE j.asset_key IS NULL AND j.available_at <= now()
                AND (NOT $2 OR (j.attempts<3 AND EXISTS(SELECT FROM press_activation a JOIN press_production p
                    ON (p.universe,p.epoch,p.generation)=(a.universe,a.epoch,a.generation)
                    WHERE a.art AND a.paused IS NULL AND p.published AND NOT p.rehearsal AND p.deadline>=a.first_deadline
                    AND (p.universe,p.epoch,p.deadline)=(e.universe,e.epoch,e.closes_at))
                    AND NOT EXISTS(SELECT FROM press_rounds r WHERE r.clipping=j.clipping AND r.outcome IN ('pending','uncertain'))))
                ORDER BY j.available_at,j.publication LIMIT 1 FOR UPDATE OF j SKIP LOCKED
            ) UPDATE press_illustrations j
            SET lease_token=$1, available_at=now()+interval '15 minutes', attempts=attempts+1
            FROM candidate c WHERE c.clipping=j.clipping
            RETURNING c.universe,j.publication,j.clipping,j.image_key",
        )
        .bind(token).bind(live)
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
            WHERE clipping=$1 AND lease_token=$2 AND asset_key IS NULL
            AND (image_key IS NULL OR image_key=$3) AND available_at>now()",
        )
        .bind(job.clipping)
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
        if !orbit_application::readable_public_text(alt)
            || !orbit_application::readable_public_text(caption)
        {
            return Err(StoreError::Conflict);
        }
        let result = sqlx::query(
            "UPDATE press_illustrations SET asset_key=$3,alt=$4,caption=$5,lease_token=NULL,last_failure=NULL
             WHERE clipping=$1 AND lease_token=$2 AND asset_key IS NULL AND image_key=$3 AND available_at>now()")
            .bind(job.clipping).bind(job.token).bind(asset_key).bind(alt).bind(caption)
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
             WHERE clipping=$1 AND lease_token=$2 AND asset_key IS NULL",
        )
        .bind(job.clipping)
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
        let articles: &mut [orbit_application::newspaper::Clipping] = match view {
            PublicPressView::Edition(edition) => &mut edition.articles,
            PublicPressView::Clipping(article) => std::slice::from_mut(article),
            _ => return Ok(()),
        };
        let ids: Vec<Uuid> = articles.iter().map(|a| a.id).collect();
        let metadata:Vec<(Uuid,String,String)>=sqlx::query_as(
            "SELECT j.clipping,j.alt,j.caption FROM press_illustrations j JOIN press_editions e ON e.id=j.publication
             WHERE e.universe=$1 AND j.clipping=ANY($2) AND j.asset_key IS NOT NULL")
            .bind(universe.0).bind(ids).fetch_all(self.read_pool()?).await.map_err(db_error)?;
        let mut by_id: std::collections::HashMap<_, _> = metadata
            .into_iter()
            .map(|(id, alt, caption)| (id, (alt, caption)))
            .collect();
        for article in articles {
            if let Some((alt, caption)) = by_id.remove(&article.id) {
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
            "SELECT j.asset_key FROM press_illustrations j JOIN press_editions e ON e.id=j.publication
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
