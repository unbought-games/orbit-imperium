use super::*;
use orbit_application::PublicPlayerAlliances;
use orbit_engine::*;
use serde_json::json;
use std::collections::BTreeSet;

pub(super) fn debris_change(
    input: InputId,
    game_at: i64,
    old: Option<&DebrisField>,
    field: &DebrisField,
) -> Option<Record> {
    let before = old.and_then(PublicDebris::from_field);
    let after = PublicDebris::from_field(field);
    if before == after {
        return None;
    }
    let kind = match (&before, &after) {
        (None, Some(_)) => "debris_appeared",
        (Some(_), None) => "debris_disappeared",
        _ => "debris_changed",
    };
    Some(Record {
        key: format!("debris:{}:{}", input, field.id),
        kind,
        source: "Galaxy debris",
        at: game_at,
        facts: json!({"coordinates":field.coordinates,"before":before,"after":after}),
    })
}

fn milestones(i: &OrderedInput, s: &GameState, c: &ChangeSet) -> Vec<Record> {
    let mut records = Vec::new();
    for b in &c.manufacturing_batches {
        if let ManufacturedItem::Ship(ship) = b.item
            && b.completed_prefix > 0
            && s.manufacturing_batches
                .get(&b.id)
                .is_some_and(|old| old.completed_prefix < b.completed_prefix)
        {
            records.push(Record {
                key: format!("first:ship:{ship:?}"),
                kind: "first_ship",
                source: "First completion recorded by the press",
                at: i.at,
                facts: json!({"ship":ship,"scope":"first recorded since coverage began"}),
            });
        }
    }
    for b in &c.constructions {
        if b.status == ConstructionStatus::Completed
            && (b.target_level == 1 || b.target_level.is_multiple_of(5))
            && b.target_level > 0
            && s.bodies
                .get(&b.body)
                .and_then(|v| v.levels.get(&b.building))
                .copied()
                .unwrap_or(0)
                < b.target_level
            && s.constructions
                .get(&b.id)
                .is_some_and(|v| v.status == ConstructionStatus::Active)
        {
            records.push(Record {
                key: format!("first:building:{:?}:{}", b.building, b.target_level),
                kind: "first_building",
                source: "First completion recorded by the press",
                at: i.at,
                facts: json!({
                    "building": b.building,
                    "level": b.target_level,
                    "scope": "first recorded since coverage began"
                }),
            });
        }
    }
    records
}

/// Called after the normal gameplay writes and before their transaction commits.
/// Do no database work on actions that produce no reportable evidence.
pub(crate) async fn capture_game_changes(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    c: &ChangeSet,
) -> Result<(), StoreError> {
    let mut records = milestones(i, s, c);
    let mut combats = Vec::new();
    if let (Some(old), Some(new)) = (&s.world, &c.world) {
        for (id, field) in &new.records.debris {
            if old.records.debris.get(id) != Some(field)
                && let Some(record) = debris_change(i.id, i.at, old.records.debris.get(id), field)
            {
                records.push(record);
            }
        }
        for g in new
            .records
            .moons
            .values()
            .filter(|g| !old.records.moons.contains_key(&g.body))
        {
            let Some(body) = c.bodies.iter().find(|b| b.id == g.body) else {
                continue;
            };
            records.push(Record {
                key: format!("moon:{}", g.body),
                kind: "moon_formed",
                source: "Galaxy moon",
                at: g.created_at,
                facts: json!({
                    "moon": g.body, "parent": g.parent, "coordinates": body.coordinates,
                    "player": body.owner, "diameter_km": g.diameter_km
                }),
            });
        }
        for loss in new
            .records
            .destroyed_moons
            .values()
            .filter(|m| !old.records.destroyed_moons.contains_key(&m.body))
        {
            records.push(Record {
                key: format!("moon-removed:{}", loss.body),
                kind: "moon_disappeared",
                source: "Galaxy moon",
                at: loss.at,
                facts: json!({
                    "moon": loss.body, "parent": loss.parent, "coordinates": loss.coordinates,
                    "player": loss.owner
                }),
            });
        }
        combats.extend(
            new.records
                .reports
                .values()
                .filter(|r| r.kind == "Combat" && !old.records.reports.contains_key(&r.id)),
        );
    }
    if records.is_empty() && combats.is_empty() {
        return Ok(());
    }
    let now = crate::ordering::now(tx).await?;
    // Consistent lock order for concurrent, otherwise independent gameplay scopes.
    records.sort_by(|a, b| a.key.cmp(&b.key));
    for mut record in records {
        record.facts["game_at"] = json!(record.at);
        record.at = now;
        record.save(tx, i.universe, i.epoch, now).await?;
    }
    for report in combats {
        let identities: sqlx::types::Json<PublicPlayerAlliances> =
            sqlx::query_scalar("SELECT identities FROM mission_report_alliances WHERE report=$1")
                .bind(report.id.0)
                .fetch_one(&mut **tx)
                .await
                .map_err(db_error)?;
        let (raid, clash) = report
            .payloads
            .values()
            .find(|p| p["kind"] == "Combat")
            .map(|p| combat_classification(p, &identities))
            .unwrap_or_default();
        // Aggregate by observed day. A delayed scheduler commit cannot revise an earlier day's edition.
        let day = now.div_euclid(86_400_000) * 86_400_000;
        sqlx::query("INSERT INTO press_combat_days(universe,epoch,day_start,battles,raids,alliance_clashes) VALUES($1,$2,$3,1,$4,$5) ON CONFLICT(universe,epoch,day_start) DO UPDATE SET battles=press_combat_days.battles+1,raids=press_combat_days.raids+EXCLUDED.raids,alliance_clashes=press_combat_days.alliance_clashes+EXCLUDED.alliance_clashes")
            .bind(i.universe.0).bind(i.epoch.0).bind(day).bind(i64::from(raid)).bind(i64::from(clash))
            .execute(&mut **tx).await.map_err(db_error)?;
    }
    Ok(())
}

fn combat_classification(payload: &Value, identities: &PublicPlayerAlliances) -> (bool, bool) {
    let raid = payload["mission"] == "Attack"
        && ["metal", "crystal", "deuterium"].iter().any(|k| {
            payload["loot"][*k]
                .as_str()
                .and_then(|n| n.parse::<i64>().ok())
                .is_some_and(|n| n > 0)
        });
    let mut attackers = BTreeSet::new();
    let mut defenders = BTreeSet::new();
    for p in payload["participants"].as_array().into_iter().flatten() {
        let Some(alliance) = p["owner"]
            .as_str()
            .and_then(|id| Uuid::parse_str(id).ok())
            .and_then(|id| identities.get(&PlayerId(id)))
        else {
            continue;
        };
        match p["side"].as_str() {
            Some("Attacker") => {
                attackers.insert(alliance.id);
            }
            Some("Defender") => {
                defenders.insert(alliance.id);
            }
            _ => {}
        }
    }
    (
        raid,
        attackers.iter().any(|a| defenders.iter().any(|b| a != b)),
    )
}
