//! A scenario commits all its edits together. Compare the Galaxy states on
//! either side of that transaction, including when several edits reuse a slot.
use super::*;
use orbit_application::WorldScenario;
use orbit_engine::{DebrisField, InputId, OperationId};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) struct ScenarioDebris {
    coordinates: Vec<Value>,
    before: BTreeMap<OperationId, DebrisField>,
}

async fn read(
    tx: &mut Tx<'_>,
    u: UniverseId,
    coords: &[Value],
) -> Result<BTreeMap<OperationId, DebrisField>, StoreError> {
    let rows: Vec<sqlx::types::Json<DebrisField>> = sqlx::query_scalar(
        "SELECT data FROM debris_fields WHERE universe=$1 AND data->'coordinates'=ANY($2)",
    )
    .bind(u.0)
    .bind(coords)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(rows.into_iter().map(|v| (v.id, v.0)).collect())
}

impl ScenarioDebris {
    pub(crate) async fn before(
        tx: &mut Tx<'_>,
        u: UniverseId,
        document: &WorldScenario,
    ) -> Result<Option<Self>, StoreError> {
        let slots = document
            .edits
            .iter()
            .filter(|e| e.op.eq_ignore_ascii_case("debris"))
            .filter_map(|e| e.planet.as_deref())
            .filter_map(|s| orbit_engine::world_edit::coordinates(s).ok())
            .collect::<BTreeSet<_>>();
        if slots.is_empty() {
            return Ok(None);
        }
        let coordinates = slots.into_iter().map(|c| json!(c)).collect::<Vec<_>>();
        let before = read(tx, u, &coordinates).await?;
        Ok(Some(Self {
            coordinates,
            before,
        }))
    }

    pub(crate) async fn capture(
        self,
        tx: &mut Tx<'_>,
        u: UniverseId,
        e: Epoch,
        id: Uuid,
        game_at: i64,
    ) -> Result<(), StoreError> {
        let now = crate::ordering::now(tx).await?;
        for (key, field) in read(tx, u, &self.coordinates).await? {
            if let Some(mut record) =
                capture::debris_change(InputId(id), game_at, self.before.get(&key), &field)
            {
                record.facts["game_at"] = json!(game_at);
                record.at = now;
                record.save(tx, u, e, now).await?;
            }
        }
        Ok(())
    }
}
