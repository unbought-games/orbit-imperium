//! Private newsroom reads. The caller supplies the authenticated universe and epoch.
//! Public observation tools and the separate, issue-scoped private release.
mod analysis;
mod campaign;
pub(crate) mod release;
pub use campaign::PublicCampaignReveal;
mod capture;
mod lookups;
mod publications;
mod scenario;
pub(crate) use scenario::ScenarioDebris;
mod search;
pub(crate) use capture::capture_game_changes;
pub(crate) use publications::{capture_publication, capture_rankings};

use crate::{PgStore, StoreError, db_error, ordering::Tx};
use orbit_application::{Epoch, UniverseId};
use orbit_engine::Coordinates;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PressEvidenceQuery {
    pub kind: Option<String>,
    pub query: Option<String>,
    pub id: Option<Uuid>,
    pub player: Option<Uuid>,
    pub alliance: Option<Uuid>,
    pub coordinates: Option<Coordinates>,
    /// Inclusive lower and exclusive upper bound, in Unix milliseconds.
    pub from_ms: Option<i64>,
    pub until_ms: Option<i64>,
    pub limit: Option<u16>,
    /// Exclusive keyset cursor, taken from the previous response.
    pub after: Option<PressEvidenceCursor>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PressEvidenceCursor {
    pub at: i64,
    pub id: Uuid,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PressEvidence {
    /// Public entity ID for a lookup, opaque citation ID for a historical observation.
    pub id: Uuid,
    pub kind: String,
    pub source: String,
    pub observed_at: i64,
    pub facts: Value,
}

#[derive(Debug, Serialize)]
pub struct PressEvidencePage {
    pub universe: UniverseId,
    pub epoch: Epoch,
    pub sampled_at: i64,
    pub results: Vec<PressEvidence>,
    pub next: Option<PressEvidenceCursor>,
}

impl PressEvidenceQuery {
    pub(super) fn page_size(&self) -> Result<usize, StoreError> {
        let n = self.limit.unwrap_or(25);
        if !(1..=100).contains(&n)
            || self.kind.as_ref().is_some_and(|s| s.len() > 64)
            || self.query.as_ref().is_some_and(|s| s.len() > 256)
            || self.from_ms.zip(self.until_ms).is_some_and(|(a, b)| a >= b)
        {
            return Err(StoreError::InvalidCursor);
        }
        Ok(usize::from(n))
    }
}

impl PgStore {
    async fn evidence_read(&self, u: UniverseId, e: Epoch) -> Result<(Tx<'_>, i64), StoreError> {
        if !self.newspaper_enabled {
            return Err(StoreError::NotFound);
        }
        // A newsroom tool may hold the sole worker connection for its lease and
        // receipt. Worker-only processes reserve control connections but no API reads.
        let pool = self.workloads.reads.as_ref().unwrap_or(&self.pool);
        let mut tx = crate::snapshots::begin(self, pool).await?;
        let epoch: Option<Uuid> = sqlx::query_scalar("SELECT epoch FROM universes WHERE id=$1")
            .bind(u.0)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?;
        if epoch != Some(e.0) {
            return Err(StoreError::EpochChanged);
        }
        let at = crate::ordering::now(&mut tx).await?;
        Ok((tx, at))
    }
}

pub(super) struct Record {
    key: String,
    kind: &'static str,
    source: &'static str,
    at: i64,
    facts: Value,
}

impl Record {
    async fn save(
        &self,
        tx: &mut Tx<'_>,
        u: UniverseId,
        e: Epoch,
        recorded_at: i64,
    ) -> Result<(), StoreError> {
        sqlx::query("INSERT INTO press_observations(universe,epoch,source_key,kind,source,observed_at,recorded_at,facts) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT(universe,epoch,source_key) DO NOTHING")
            .bind(u.0).bind(e.0).bind(&self.key).bind(self.kind).bind(self.source)
            .bind(self.at).bind(recorded_at).bind(&self.facts).execute(&mut **tx).await.map_err(db_error)?;
        Ok(())
    }
}

pub(crate) async fn record_war(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    war: &orbit_application::AllianceWar,
    at: i64,
) -> Result<(), StoreError> {
    Record {
        key: format!("alliance-war:{}", war.id),
        kind: "war_declared",
        source: "Public declaration of war",
        at,
        facts: serde_json::json!({
            "war": war.id, "declarer": war.declarer, "opponent": war.opponent,
            "starts_at": war.starts_at, "scheduled_end": war.ends_at,
        }),
    }
    .save(tx, u, e, at)
    .await
}
