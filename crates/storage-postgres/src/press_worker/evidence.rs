use super::*;
use crate::press_evidence::{PressEvidencePage, PressEvidenceQuery};
use chrono::DateTime;

pub(super) const FACT_TIMES: &[&str] = &["game_at", "baseline_at", "closed_at"];

pub(super) fn utc_time(ms: i64) -> Option<String> {
    DateTime::from_timestamp_millis(ms).map(|at| at.format("%Y-%m-%d %H:%M:%S UTC").to_string())
}

// Add display dates to the tool response. Keep facts, numeric filters, and the
// pagination cursor exactly as supplied by the evidence store.
fn render_page(page: PressEvidencePage) -> Result<Value, StoreError> {
    let mut result = serde_json::to_value(page).map_err(|_| StoreError::CorruptData)?;
    let sampled_at = result["sampled_at"].as_i64().and_then(utc_time);
    result["sampled_at_utc"] = json!(sampled_at);
    for row in result["results"]
        .as_array_mut()
        .ok_or(StoreError::CorruptData)?
    {
        row["observed_at_utc"] = json!(row["observed_at"].as_i64().and_then(utc_time));
        for key in FACT_TIMES {
            if let Some(date) = row["facts"][*key].as_i64().and_then(utc_time) {
                row[format!("{key}_utc")] = Value::String(date);
            }
        }
    }
    Ok(result)
}

impl PgStore {
    pub(super) async fn worker_evidence(
        &self,
        t: &Turn,
        name: &str,
        args: &Value,
        now: i64,
    ) -> Result<Value, StoreError> {
        let mut q: PressEvidenceQuery =
            serde_json::from_value(args.clone()).map_err(|_| StoreError::InvalidCursor)?;
        q.limit = Some(q.limit.unwrap_or(8).min(20));
        let u = UniverseId(t.universe);
        let e = Epoch(t.epoch);
        let page = if name == "look_up_universe" {
            // A live lookup samples current state. For a historical playback we
            // can return only previously observed facts, never backdate a live sample.
            let bound = if t.history.pointer("/0/controlled_clock") == Some(&Value::Bool(true)) {
                now.min(t.deadline)
            } else {
                t.deadline
            };
            let until = bound.saturating_add(1);
            q.until_ms = Some(q.until_ms.unwrap_or(until).min(until));
            self.look_up_universe(u, e, &q).await?
        } else {
            self.search_observations_as_of(u, e, &q, Some(now.min(t.deadline)))
                .await?
        };
        render_page(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::press_evidence::{PressEvidence, PressEvidenceCursor};

    #[test]
    fn evidence_distinguishes_game_time_from_later_observation_and_preserves_paging() {
        let id = Uuid::nil();
        let game: i64 = 1_796_009_788_258;
        let observed = 1_796_010_344_604;
        let facts = json!({"ship":"Cruiser","game_at":game});
        let cursor = PressEvidenceCursor { at: observed, id };
        let page = render_page(PressEvidencePage {
            universe: UniverseId(id),
            epoch: Epoch(id),
            sampled_at: 1_796_040_000_000,
            results: vec![PressEvidence {
                id,
                kind: "first_ship".into(),
                source: "Shipyard".into(),
                observed_at: observed,
                facts: facts.clone(),
            }],
            next: Some(cursor.clone()),
        })
        .unwrap();
        assert_eq!(page["sampled_at_utc"], "2026-11-30 12:00:00 UTC");
        assert_eq!(page["results"][0]["game_at_utc"], "2026-11-30 03:36:28 UTC");
        assert_eq!(
            page["results"][0]["observed_at_utc"],
            "2026-11-30 03:45:44 UTC"
        );
        assert_eq!(page["results"][0]["facts"], facts);
        assert_eq!(page["next"], json!(cursor));
    }
}
