use super::*;
use orbit_engine::{DebrisField, PublicDebris};
use serde_json::json;
use sqlx::Row;

impl PressEvidenceQuery {
    fn includes(&self, kind: &str) -> bool {
        self.kind.as_deref().is_none_or(|v| v == kind)
    }

    fn matches(&self, item: &PressEvidence) -> bool {
        self.id.is_none_or(|id| id == item.id)
            && self
                .player
                .is_none_or(|id| item.facts["player"] == json!(id))
            && self
                .alliance
                .is_none_or(|id| item.facts["alliance"] == json!(id))
            && self
                .coordinates
                .is_none_or(|c| item.facts["coordinates"] == json!(c))
            && self.after.as_ref().is_none_or(|c| item.id > c.id)
            && self.query.as_deref().is_none_or(|q| {
                format!("{} {} {}", item.kind, item.source, item.facts)
                    .to_lowercase()
                    .contains(&q.to_lowercase())
            })
    }
}

fn current(id: Uuid, kind: &str, source: &str, at: i64, facts: Value) -> PressEvidence {
    PressEvidence {
        id,
        kind: kind.into(),
        source: source.into(),
        observed_at: at,
        facts,
    }
}

async fn standings(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    now: i64,
    q: &PressEvidenceQuery,
) -> Result<Vec<PressEvidence>, StoreError> {
    let Some(roster) = crate::rankings::score_roster(tx, u, e).await? else {
        return Ok(Vec::new());
    };
    let mut results = Vec::new();
    if q.includes("player") {
        for row in roster
            .player_rows(None)
            .map_err(|_| StoreError::CorruptData)?
        {
            let player = current(
                row.player.0,
                "player",
                "High Scores",
                now,
                json!({
                    "player": row.player, "username": row.username, "rank": row.rank, "points": row.points,
                    "alliance": row.alliance.as_ref().map(|a|a.id),
                    "alliance_name": row.alliance.as_ref().map(|a|&a.name),
                    "alliance_tag": row.alliance.as_ref().map(|a|&a.tag),
                }),
            );
            if q.matches(&player) {
                results.push(player);
            }
        }
    }
    if q.includes("alliance") {
        for row in roster
            .alliance_rows(None)
            .map_err(|_| StoreError::CorruptData)?
        {
            let alliance = current(
                row.alliance.id,
                "alliance",
                "High Scores",
                now,
                json!({
                    "alliance": row.alliance.id, "name": row.alliance.name, "tag": row.alliance.tag,
                    "member_count": row.member_count, "rank": row.rank, "points": row.points,
                    "average_points": row.average_points
                }),
            );
            if q.matches(&alliance) {
                results.push(alliance);
            }
        }
    }
    Ok(results)
}

async fn debris(
    tx: &mut Tx<'_>,
    u: UniverseId,
    now: i64,
    q: &PressEvidenceQuery,
    limit: usize,
) -> Result<Vec<PressEvidence>, StoreError> {
    let mut after = q.after.as_ref().map(|c| c.id);
    let mut results = Vec::new();
    // Reuse Galaxy's visibility and rounding rules even on an empty marker
    // or a free-text query. Scan a bounded batch of candidate fields at a time.
    const BATCH: i64 = 128;
    loop {
        let fields: Vec<sqlx::types::Json<DebrisField>> = sqlx::query_scalar(
            "SELECT data FROM debris_fields WHERE universe=$1
            AND ($2::uuid IS NULL OR id=$2) AND ($3::jsonb IS NULL OR data->'coordinates'=$3)
            AND ($4::uuid IS NULL OR id>$4) AND data->>'marker_present'='true' ORDER BY id LIMIT $5")
            .bind(u.0).bind(q.id).bind(q.coordinates.map(|c| json!(c))).bind(after).bind(BATCH)
            .fetch_all(&mut **tx).await.map_err(db_error)?;
        let exhausted = fields.len() < BATCH as usize;
        for field in fields {
            after = Some(field.id.0);
            if let Some(view) = PublicDebris::from_field(&field) {
                let item = current(
                    field.id.0,
                    "debris",
                    "Galaxy",
                    now,
                    json!({"coordinates": field.coordinates, "field": view}),
                );
                if q.matches(&item) {
                    results.push(item);
                    if results.len() > limit {
                        return Ok(results);
                    }
                }
            }
        }
        if exhausted {
            return Ok(results);
        }
    }
}

impl PgStore {
    /// A controlled run may only use a lookup as it was actually sampled.
    /// Reuse the public projection saved when that snapshot was cited.
    pub(crate) async fn archived_press_lookups(
        &self,
        u: UniverseId,
        e: Epoch,
        q: &PressEvidenceQuery,
        as_of: i64,
    ) -> Result<PressEvidencePage, StoreError> {
        let limit = q.page_size()?;
        let (mut tx, database_now) = self.evidence_read(u, e).await?;
        let at = as_of.min(database_now);
        let rows: Vec<(String, String, String, i64, Value)> = sqlx::query_as(
            "WITH latest AS (
                SELECT DISTINCT ON (split_part(source_key,':',2))
                    split_part(source_key,':',2) AS entity,split_part(source_key,':',4) AS entity_kind,
                    source,observed_at,facts
                FROM press_observations WHERE universe=$1 AND epoch=$2 AND kind='public_lookup'
                  AND source_key LIKE 'lookup:%' AND observed_at<=$3 AND recorded_at<=$3
                ORDER BY split_part(source_key,':',2),observed_at DESC,position DESC
             )
             SELECT entity,entity_kind,source,observed_at,facts FROM latest
             WHERE ($4::text IS NULL OR entity_kind=lower($4))
               AND ($5::text IS NULL OR entity=$5)
               AND ($6::text IS NULL OR facts->>'player'=$6)
               AND ($7::text IS NULL OR facts->>'alliance'=$7)
               AND ($8::jsonb IS NULL OR facts->'coordinates'=$8)
               AND ($9::text IS NULL OR strpos(lower(entity_kind||' '||source||' '||facts::text),lower($9))>0)
               AND ($10::text IS NULL OR entity>$10)
               AND ($11::bigint IS NULL OR observed_at>=$11) AND ($12::bigint IS NULL OR observed_at<$12)
             ORDER BY entity LIMIT $13"
        ).bind(u.0).bind(e.0).bind(at).bind(&q.kind).bind(q.id.map(|id|id.to_string()))
            .bind(q.player.map(|id|id.to_string())).bind(q.alliance.map(|id|id.to_string()))
            .bind(q.coordinates.map(|c|json!(c))).bind(&q.query)
            .bind(q.after.as_ref().map(|c|c.id.to_string())).bind(q.from_ms).bind(q.until_ms)
            .bind((limit+1) as i64).fetch_all(&mut *tx).await.map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        let mut results = Vec::new();
        for (entity, kind, source, observed_at, facts) in rows {
            results.push(PressEvidence {
                id: entity.parse().map_err(|_| StoreError::CorruptData)?,
                kind,
                source,
                observed_at,
                facts,
            });
        }
        let next = if results.len() > limit {
            results.truncate(limit);
            results.last().map(|s| PressEvidenceCursor { at, id: s.id })
        } else {
            None
        };
        Ok(PressEvidencePage {
            universe: u,
            epoch: e,
            sampled_at: at,
            results,
            next,
        })
    }

    /// Read the public face of current committed gameplay in one repeatable-read snapshot.
    /// Supported kinds are universe, player, alliance, planet, moon, and debris.
    pub async fn look_up_universe(
        &self,
        u: UniverseId,
        e: Epoch,
        q: &PressEvidenceQuery,
    ) -> Result<PressEvidencePage, StoreError> {
        let limit = q.page_size()?;
        let (mut tx, now) = self.evidence_read(u, e).await?;
        let mut results = Vec::new();
        if q.from_ms.is_none_or(|t| now >= t) && q.until_ms.is_none_or(|t| now < t) {
            if q.includes("universe") {
                let facts: Value = sqlx::query_scalar(
                    "SELECT jsonb_build_object('name',name,
                        'players',(SELECT count(*) FROM universe_memberships WHERE universe=$1),
                        'alliances',(SELECT count(*) FROM alliances WHERE universe=$1 AND epoch=$2),
                        'planets',(SELECT count(*) FROM bodies WHERE universe=$1 AND kind='Planet'),
                        'moons',(SELECT count(*) FROM moon_genesis WHERE universe=$1))
                     FROM universes WHERE id=$1",
                )
                .bind(u.0)
                .bind(e.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_error)?;
                let fact = current(u.0, "universe", "Galaxy and standings", now, facts);
                if q.matches(&fact) {
                    results.push(fact);
                }
            }
            if (q.includes("player") || q.includes("alliance")) && q.coordinates.is_none() {
                results.extend(standings(&mut tx, u, e, now, q).await?);
            }
            if q.includes("planet") || q.includes("moon") {
                let coords = q.coordinates;
                let rows = sqlx::query(include_str!("bodies.sql"))
                    .bind(u.0)
                    .bind(e.0)
                    .bind(&q.kind)
                    .bind(q.id)
                    .bind(q.player)
                    .bind(q.alliance)
                    .bind(coords.map(|c| i64::from(c.galaxy)))
                    .bind(coords.map(|c| i64::from(c.system)))
                    .bind(coords.map(|c| i64::from(c.position)))
                    .bind(&q.query)
                    .bind(q.after.as_ref().map(|c| c.id))
                    .bind((limit + 1) as i64)
                    .fetch_all(&mut *tx)
                    .await
                    .map_err(db_error)?;
                for row in rows {
                    results.push(current(
                        row.try_get("id").map_err(db_error)?,
                        row.try_get("kind").map_err(db_error)?,
                        "Galaxy",
                        now,
                        row.try_get("facts").map_err(db_error)?,
                    ));
                }
            }
            if q.includes("debris") && q.player.is_none() && q.alliance.is_none() {
                results.extend(debris(&mut tx, u, now, q, limit).await?);
            }
        }
        tx.commit().await.map_err(db_error)?;
        results.sort_by_key(|v| v.id);
        let next = if results.len() > limit {
            results.truncate(limit);
            results
                .last()
                .map(|v| PressEvidenceCursor { at: now, id: v.id })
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
