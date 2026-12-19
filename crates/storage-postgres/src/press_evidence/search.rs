use super::*;
use sqlx::Row;

// These names describe what the public feed can establish. A disappearing
// field is a salvage lead, never proof of who collected it.
fn related_kinds(term: &str) -> Vec<String> {
    let normalized = term.trim().to_lowercase().replace([' ', '-'], "_");
    let kinds: &[&str] = match normalized.as_str() {
        "harvest" | "harvested" | "salvage" | "debris" => {
            &["debris_appeared", "debris_changed", "debris_disappeared"]
        }
        "combat" | "battle" | "battles" | "raid" | "raids" => &["combat_totals"],
        "ship" | "shipbuilding" | "shipyard" => &["first_ship"],
        "building" | "construction" => &["first_building"],
        "moon" | "moons" => &["moon_formed", "moon_disappeared"],
        "war" | "wars" | "alliance_war" | "war_declaration" => &["war_declared"],
        "standings" | "scores" => &["player_standing", "alliance_standing"],
        _ => return vec![normalized],
    };
    kinds.iter().map(|s| (*s).to_owned()).collect()
}

impl PgStore {
    /// Search immutable public observations, or pass an observation ID to reopen it.
    pub async fn search_observations(
        &self,
        u: UniverseId,
        e: Epoch,
        q: &PressEvidenceQuery,
    ) -> Result<PressEvidencePage, StoreError> {
        let (mut tx, now) = self.evidence_read(u, e).await?;
        let page = Self::search_observations_as_of(&mut tx, u, e, q, now, i64::MAX).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(page)
    }

    pub(crate) async fn search_observations_as_of(
        tx: &mut Tx<'_>,
        u: UniverseId,
        e: Epoch,
        q: &PressEvidenceQuery,
        now: i64,
        wire_head: i64,
    ) -> Result<PressEvidencePage, StoreError> {
        let limit = q.page_size()?;
        let rows = sqlx::query(include_str!("search.sql"))
            .bind(u.0)
            .bind(e.0)
            .bind(now)
            .bind(q.kind.as_deref().map(related_kinds))
            .bind(q.id)
            .bind(q.player)
            .bind(q.alliance)
            .bind(q.coordinates.map(|coords| serde_json::json!(coords)))
            .bind(&q.query)
            .bind(q.from_ms)
            .bind(q.until_ms)
            .bind(q.after.as_ref().map(|v| v.at))
            .bind(q.after.as_ref().map(|v| v.id))
            .bind((limit + 1) as i64)
            .bind(q.query.as_deref().map(related_kinds))
            .bind(wire_head)
            .fetch_all(&mut **tx)
            .await
            .map_err(db_error)?;
        let mut results = rows
            .into_iter()
            .map(|r| {
                Ok(PressEvidence {
                    id: r.try_get("id").map_err(db_error)?,
                    kind: r.try_get("kind").map_err(db_error)?,
                    source: r.try_get("source").map_err(db_error)?,
                    observed_at: r.try_get("observed_at").map_err(db_error)?,
                    facts: r.try_get("facts").map_err(db_error)?,
                })
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        let next = if results.len() > limit {
            results.truncate(limit);
            results.last().map(|v| PressEvidenceCursor {
                at: v.observed_at,
                id: v.id,
            })
        } else {
            None
        };
        Ok(PressEvidencePage {
            universe: u,
            epoch: e,
            sampled_at: now,
            results,
            next,
        })
    }
}
