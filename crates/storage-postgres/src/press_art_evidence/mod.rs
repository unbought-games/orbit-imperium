//! Public visual evidence for one printed clipping. Only this module constructs
//! reference sources. The provider sees labels and raster pixels, never storage keys.
mod appearance;
mod emblem;
mod projection;
mod reference;
mod shared;
pub use reference::{PressArtImage, PressArtReference};
pub(crate) use shared::freeze_shared_liveries;

use crate::{PgStore, db_error};
use orbit_application::{Clipping, Epoch, PressAttachment, SourceRef, StoreError, UniverseId};
use serde::Serialize;
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

#[derive(Serialize)]
pub struct PressArtBrief {
    pub byline: String,
    pub desk: String,
    /// Private caption guidance. Never serialize in an article, clipping or public response.
    #[serde(skip)]
    pub persona: String,
    pub headline: String,
    pub dek: String,
    pub section: String,
    pub body: String,
    pub evidence: Vec<PressArtFact>,
    pub references: Vec<PressArtReference>,
}

#[derive(Serialize)]
pub struct PressArtFact {
    pub source: String,
    pub observed_at: i64,
    pub detail: String,
}

#[derive(Clone)]
pub(crate) struct PressArtCosmetics {
    catalog: orbit_application::InsigniaCatalog,
    policy: orbit_application::CosmeticPolicy,
    profiles: Option<std::sync::Arc<dyn orbit_application::PublicCosmeticEvidenceSource>>,
}

impl Default for PressArtCosmetics {
    fn default() -> Self {
        Self {
            catalog: Default::default(),
            policy: orbit_application::CosmeticPolicy::Supporter,
            profiles: None,
        }
    }
}

impl PgStore {
    /// Mount the same installed content and policy used for public profile display.
    pub fn with_press_art_catalog(
        mut self,
        policy: orbit_application::CosmeticPolicy,
        mut catalog: orbit_application::InsigniaCatalog,
    ) -> Self {
        catalog.account_observation = None;
        self.press_art_cosmetics = std::sync::Arc::new(PressArtCosmetics {
            catalog,
            policy,
            profiles: None,
        });
        self
    }

    /// Use the same account evidence resolver as public player profile reads.
    pub fn with_press_art_profiles(
        mut self,
        profiles: std::sync::Arc<dyn orbit_application::PublicCosmeticEvidenceSource>,
    ) -> Self {
        std::sync::Arc::make_mut(&mut self.press_art_cosmetics).profiles = Some(profiles);
        self
    }

    pub async fn press_art_brief(
        &self,
        universe: UniverseId,
        edition: Uuid,
        clipping: Uuid,
    ) -> Result<PressArtBrief, StoreError> {
        if !self.newspaper_enabled {
            return Err(StoreError::NotFound);
        }
        let pool = self.workloads.reads.as_ref().unwrap_or(&self.pool);
        let mut tx = crate::snapshots::begin(self, pool).await?;
        let row = sqlx::query("SELECT e.epoch, article, r.data->'sources' AS sources,
            COALESCE(staff.desk,house.desk,'archive') AS caption_desk,
            COALESCE(p.controls->>staff.desk,staff.persona, CASE house.desk WHEN 'census' THEN 'A precise census desk, attentive to dates and comparisons.' WHEN 'editorial' THEN 'The formal house voice of the editor’s office.' ELSE 'The newspaper archive desk, factual and concise.' END) AS caption_voice
            FROM press_editions e JOIN press_illustrations j ON j.publication=e.id AND j.clipping=$3 CROSS JOIN LATERAL jsonb_array_elements(e.edition->'articles') article
            JOIN press_records r ON r.id=$3 AND r.kind='Clipping'
            LEFT JOIN press_production p ON p.universe=e.universe AND p.epoch=e.epoch AND p.deadline=e.closes_at AND p.published
            LEFT JOIN press_staff staff ON staff.id=r.credited_staff AND staff.universe=r.universe AND staff.epoch=r.epoch
            LEFT JOIN press_house_bylines house ON house.id=r.credited_house AND house.universe=r.universe AND house.epoch=r.epoch
            WHERE e.universe=$1 AND e.id=$2 AND r.universe=e.universe AND r.epoch=e.epoch
            AND article->>'id'=$3::text AND r.data#>>'{article,edition}'=$2::text")
            .bind(universe.0).bind(edition).bind(clipping).fetch_optional(&mut *tx).await.map_err(db_error)?
            .ok_or(StoreError::NotFound)?;
        let epoch = Epoch(row.try_get("epoch").map_err(db_error)?);
        let article = row
            .try_get::<sqlx::types::Json<Clipping>, _>("article")
            .map_err(db_error)?
            .0;
        let sources = row
            .try_get::<sqlx::types::Json<Vec<SourceRef>>, _>("sources")
            .map_err(db_error)?
            .0;
        let mut visual = projection::VisualEvidence::default();
        let mut shared_refs = Vec::new();
        for source in sources {
            match source.kind.as_str() {
                "Observation" => {
                    let row=sqlx::query("SELECT kind,observed_at,facts FROM press_observations WHERE universe=$1 AND epoch=$2 AND id=$3")
                        .bind(universe.0).bind(epoch.0).bind(source.id).fetch_optional(&mut *tx).await.map_err(db_error)?;
                    if let Some(row) = row {
                        visual.observation(
                            row.try_get("kind").map_err(db_error)?,
                            row.try_get("observed_at").map_err(db_error)?,
                            &row.try_get("facts").map_err(db_error)?,
                        );
                    }
                }
                "Tip" | "Dispute" => {
                    let row=sqlx::query("SELECT data->'attachment' AS attachment,
                            CASE WHEN data->>'attribution'='Signed' THEN data->'author' END AS byline,at_ms
                            FROM press_records WHERE universe=$1 AND epoch=$2 AND id=$3 AND kind=$4")
                        .bind(universe.0).bind(epoch.0).bind(source.id).bind(&source.kind)
                        .fetch_optional(&mut *tx).await.map_err(db_error)?;
                    if let Some(row) = row {
                        if let Some(a) = row
                            .try_get::<Option<Value>, _>("attachment")
                            .map_err(db_error)?
                            .filter(|v| !v.is_null())
                        {
                            let attached: PressAttachment =
                                serde_json::from_value(a).map_err(|_| StoreError::CorruptData)?;
                            visual.attachment(&attached);
                        }
                        if let Some(byline) = row
                            .try_get::<Option<Value>, _>("byline")
                            .map_err(db_error)?
                        {
                            visual.signed_byline(&byline, row.try_get("at_ms").map_err(db_error)?);
                            if let Some(name) = byline["name"].as_str() {
                                shared_refs.extend(
                                    shared::submitted_liveries(&mut tx, source.id, name).await?,
                                );
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        shared_refs.extend(
            appearance::references(
                &mut tx,
                universe,
                epoch,
                &article,
                &visual,
                &self.press_art_cosmetics,
            )
            .await?,
        );
        tx.commit().await.map_err(db_error)?;
        Ok(PressArtBrief {
            byline: article.byline,
            desk: row.try_get("caption_desk").map_err(db_error)?,
            persona: row.try_get("caption_voice").map_err(db_error)?,
            headline: article.headline,
            dek: article.dek,
            section: article.section,
            body: article.body,
            evidence: visual.facts,
            references: shared_refs,
        })
    }
}
