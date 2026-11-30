use super::*;
use crate::press_evidence::PressEvidenceQuery;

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
        serde_json::to_value(page).map_err(|_| StoreError::CorruptData)
    }
}
