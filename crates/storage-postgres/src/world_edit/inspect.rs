use super::*;
use std::collections::BTreeMap;
/// Count committed ban edits, including expired or lifted decisions. Lifts and
/// receipts predating categories cannot contribute. Read only the stable empire ID.
async fn offense_counts<'e>(
    db: impl sqlx::PgExecutor<'e>,
    u: UniverseId,
    player: PlayerId,
) -> Result<BTreeMap<BanCategory, i64>> {
    let rows = sqlx::query_as::<_, (sqlx::types::Json<BanCategory>, i64)>(
        "SELECT edit->'moderation'->'category', count(*)
         FROM world_edit_receipts r CROSS JOIN LATERAL jsonb_array_elements(r.result->'edits') edit
         WHERE r.universe=$1 AND lower(edit->>'op')='ban'
           AND edit->'moderation'->>'player'=$2 AND edit->'moderation'->>'category' IS NOT NULL
         GROUP BY 1",
    )
    .bind(u.0)
    .bind(player.to_string())
    .fetch_all(db)
    .await?;
    let mut counts = BTreeMap::from([
        (BanCategory::Bashing, 0),
        (BanCategory::Harassment, 0),
        (BanCategory::InappropriateContent, 0),
    ]);
    counts.extend(
        rows.into_iter()
            .map(|(category, count)| (category.0, count)),
    );
    Ok(counts)
}

impl PgStore {
    /// Number of previous categorized bans for this empire as of this read.
    pub async fn ban_offense_counts(
        &self,
        u: UniverseId,
        player: PlayerId,
    ) -> Result<BTreeMap<BanCategory, i64>> {
        offense_counts(&self.pool, u, player).await
    }

    /// Operator-only history from the same transaction that applied each decision.
    pub async fn ban_history(&self, u: UniverseId, user: &str) -> Result<Value> {
        let mut tx = crate::snapshots::begin(self, &self.pool).await?;
        let player = players::resolve(&mut tx, u, user).await?;
        let events: Vec<Value> = sqlx::query_scalar(
            "SELECT jsonb_build_object('operation_id', r.operation_id, 'applied_at', r.applied_at,
                        'category', edit->'moderation'->'category',
                        'op', lower(edit->>'op'), 'until', edit->'moderation'->'until',
                        'reason', edit->'moderation'->'reason', 'operator_notes', edit->'moderation'->'operator_notes',
                        'force_vacation', edit->'moderation'->'force_vacation')
               FROM world_edit_receipts r
               CROSS JOIN LATERAL jsonb_array_elements(r.result->'edits') WITH ORDINALITY AS entries(edit, idx)
              WHERE r.universe=$1 AND lower(edit->>'op') IN ('ban', 'unban')
                AND (edit->'moderation'->>'player'=$2 OR
                     (NOT (edit ? 'moderation') AND lower(trim(edit->>'user'))=$3))
              ORDER BY r.applied_at, (edit->'moderation'->>'sequence')::bigint NULLS FIRST, r.operation_id, idx"
        )
        .bind(u.0).bind(player.to_string()).bind(user.trim().to_lowercase())
        .fetch_all(&mut *tx).await?;
        let counts = offense_counts(&mut *tx, u, player).await?;
        Ok(json!({"universe": u, "player": player, "offense_counts": counts, "history": events}))
    }

    pub async fn inspect_world(
        &self,
        u: UniverseId,
        user: Option<&str>,
        planet: Option<&str>,
    ) -> Result<Value> {
        let mut tx = crate::snapshots::begin(self, &self.pool).await?;
        let at = now(&mut tx).await?;
        let rules = crate::facts::rules(&mut tx, u).await?;
        let epoch = Epoch(
            sqlx::query_scalar("SELECT epoch FROM universes WHERE id=$1")
                .bind(u.0)
                .fetch_one(&mut *tx)
                .await?,
        );
        let state = crate::world::load(
            &mut tx,
            u,
            epoch,
            &rules,
            &Input::Command(Command::RecallFleet {
                fleet: FleetId::default(),
            }),
            None,
        )
        .await?;
        let names:Vec<(Uuid,String)>=sqlx::query_as("SELECT m.player,a.name FROM universe_memberships m JOIN accounts a ON a.id=m.account WHERE m.universe=$1").bind(u.0).fetch_all(&mut *tx).await?;
        let names: BTreeMap<_, _> = names.into_iter().map(|(p, n)| (PlayerId(p), n)).collect();
        let owner = if let Some(n) = user {
            Some(players::resolve(&mut tx, u, n).await?)
        } else {
            None
        };
        let coord = planet.map(coordinates).transpose()?;
        let bodies = state.bodies.values()
            .filter(|b| owner.is_none_or(|p| b.owner == p) && coord.is_none_or(|c| b.coordinates == c))
            .map(|b| -> Result<Value> {
                Ok(json!({
                    "planet": coordinate_label(b.coordinates), "name": b.name, "user": names.get(&b.owner),
                    "fields": body_field_capacity(b, &rules)?, "base_fields": b.fields,
                    "resources": b.checkpoint.amounts.values().map(|n| n / SCALE), "buildings": b.levels,
                    "production": state.production_settings.get(&b.id).map(|record| &record.settings),
                    "ships": state.inventories.iter().filter(|x| x.body == b.id)
                        .map(|x| json!({"item": x.item, "count": x.count})).collect::<Vec<_>>()
                }))
            }).collect::<Result<Vec<_>>>()?;
        let players: Vec<_> = state.research.values().filter(|r| owner.is_none_or(|p| r.owner == p)).map(|r| {
            let policy = state.world.as_ref().and_then(|w| w.records.policies.get(&r.owner));
            json!({
                "user": names.get(&r.owner), "research": r.levels, "policy": policy,
                "active_ban_until": policy.and_then(|p| p.gameplay_ban_until.filter(|end| at < *end)),
            })
        }).collect();
        Ok(
            json!({"universe":u,"planets":bodies,"players":players,"catalog":rules.artifact.catalog,"queues":{"buildings":state.constructions,"research":state.research_operations,"manufacturing":state.manufacturing_batches}}),
        )
    }
}
