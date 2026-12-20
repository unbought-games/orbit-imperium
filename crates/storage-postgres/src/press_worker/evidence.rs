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

/// Only the already-permitted projection crosses this boundary. Stored source
/// records and tool receipts retain their original units for replay and audit.
pub fn newsroom_view(mut value: Value) -> Value {
    present(&mut value, false);
    value
}

fn present(value: &mut Value, report: bool) {
    if let Some(items) = value.as_array_mut() {
        for item in items {
            present(item, report);
        }
        return;
    }
    let Some(object) = value.as_object_mut() else {
        return;
    };
    if let (Some(g), Some(s), Some(p)) = (
        object.get("galaxy").and_then(Value::as_u64),
        object.get("system").and_then(Value::as_u64),
        object.get("position").and_then(Value::as_u64),
    ) {
        object.insert("display".into(), json!(format!("{g}:{s}:{p}")));
    }
    // Attached recipient reports use fixed-point integers. Public galaxy
    // observations already use whole units and must never be scaled again.
    if report {
        for key in ["metal", "crystal", "deuterium"] {
            if let Some(amount) = object.get_mut(key)
                && let Some(raw) = amount.as_u64().or_else(|| amount.as_str()?.parse().ok())
            {
                let scale = orbit_engine::SCALE as u64;
                let formatted = format!("{}.{:06}", raw / scale, raw % scale);
                *amount = json!(formatted.trim_end_matches('0').trim_end_matches('.'));
            }
        }
    }
    let attachment = object.contains_key("observed_at")
        && object.get("payload").is_some_and(|p| p["kind"].is_string());
    if attachment {
        object.insert(
            "resource_units".into(),
            json!("player-visible resource units"),
        );
    }
    for (key, child) in object {
        present(child, report || (attachment && key == "payload"));
    }
}

impl PgStore {
    pub(super) async fn worker_evidence(
        &self,
        tx: &mut Tx<'_>,
        t: &Turn,
        name: &str,
        args: &Value,
        now: i64,
    ) -> Result<Value, StoreError> {
        let now = now.min(t.deadline).min(crate::ordering::now(tx).await?);
        if name == "query_history" {
            if t.generation.is_none() {
                return Err(StoreError::NotFound);
            }
            return crate::press_evidence::release::query(tx, t.production, now, args).await;
        }
        let (bound, wire_head) = if t.generation.is_some() {
            sqlx::query_as::<_, (i64, i64)>(
                "SELECT cutoff,wire_head FROM press_evidence_releases
                WHERE production=$1 AND captured_at<=$2",
            )
            .bind(t.production)
            .bind(now)
            .fetch_optional(&mut **tx)
            .await
            .map_err(db_error)?
            .ok_or(StoreError::StaleClaim)?
        } else {
            (now, i64::MAX)
        };
        let mut q: PressEvidenceQuery = tools::arguments(name, args)?;
        q.limit = Some(q.limit.unwrap_or(20).clamp(1, 100));
        let u = UniverseId(t.universe);
        let e = Epoch(t.epoch);
        let controlled = t.history.pointer("/0/controlled_clock") == Some(&Value::Bool(true));
        let mut historical = false;
        let page = if name == "look_up_universe" && t.generation.is_some() {
            // An upgraded assignment has no access to the live Galaxy.
            return Err(StoreError::NotFound);
        } else if name == "look_up_universe" {
            // A live lookup samples current state. For a historical playback we
            // can return only previously observed facts, never backdate a live sample.
            let bound = if controlled {
                now.min(t.deadline)
            } else {
                t.deadline
            };
            let until = bound.saturating_add(1);
            q.until_ms = Some(q.until_ms.unwrap_or(until).min(until));
            let current = self.look_up_universe(u, e, &q).await?;
            if controlled && current.sampled_at > bound {
                historical = true;
                self.archived_press_lookups(u, e, &q, bound).await?
            } else {
                current
            }
        } else {
            Self::search_observations_as_of(tx, u, e, &q, bound, wire_head).await?
        };
        let mut result = render_page(page)?;
        if historical {
            result["provenance"] = json!(
                "Historical replay. Each result is the last recorded public lookup for that entity. An empty result means no matching sample was retained."
            );
        }
        if name == "search_observations" && result["results"].as_array().is_some_and(Vec::is_empty)
        {
            result["search_help"] = json!(
                "Public observations cover standings, debris changes, moons, building and ship milestones, daily combat totals and public campaign events. Use query_history for individual battles or salvage receipts, and search_newsroom for tips."
            );
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::press_evidence::{PressEvidence, PressEvidenceCursor};

    #[test]
    fn report_amounts_and_coordinates_are_presented_without_rescaling_galaxy_evidence() {
        let target = json!({"galaxy":1,"system":18,"position":7});
        let view = newsroom_view(json!({
            "records":[{"data":{"attachment":{"observed_at":42,"payload":{
                "kind":"Combat","target":target,"debris":{"metal":"1163500000000","crystal":2}
            }}}}],
            "facts":{"coordinates":target, "after":{"metal":"1163500"}}
        }));
        let payload = &view["records"][0]["data"]["attachment"]["payload"];
        assert_eq!(payload["target"]["display"], "1:18:7");
        assert_eq!(payload["debris"]["metal"], "1163500");
        assert_eq!(payload["debris"]["crystal"], "0.000002");
        assert_eq!(view["facts"]["after"]["metal"], "1163500");
    }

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
