//! Freeze private reporting evidence before any desk opens. Every SELECT
//! supplied by a model runs in a fresh, isolated SQLite database, never here.
use super::*;
use orbit_application::ArticleDraft;
use serde_json::json;

const DELAY: i64 = 172_800_000;

type Scope = (Uuid, Uuid, i64, i64, Option<i64>, Option<i64>);

pub(crate) async fn open(tx: &mut Tx<'_>, production: Uuid, now: i64) -> Result<(), StoreError> {
    let scope: Option<Scope> = sqlx::query_as(
        "SELECT p.universe,p.epoch,p.deadline,u.started_at,
         (SELECT max(closes_at) FROM press_editions WHERE universe=p.universe
            AND epoch=p.epoch AND closes_at<p.deadline),
         (SELECT max(r.cutoff) FROM press_evidence_releases r JOIN press_production last
            ON last.id=r.production WHERE last.universe=p.universe AND last.epoch=p.epoch
            AND last.deadline<p.deadline)
         FROM press_production p JOIN universes u ON p.universe=u.id AND p.epoch=u.epoch
         WHERE p.id=$1 AND p.generation IS NOT NULL
           AND NOT EXISTS(SELECT FROM press_evidence_releases WHERE production=p.id)",
    )
    .bind(production)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?;
    let Some((u, e, deadline, start, previous, last_cutoff)) = scope else {
        return Ok(());
    };
    let now = now.min(deadline);
    let cutoff = (deadline - DELAY).min(now);
    // Overlap the last pass for delayed completions and late observations.
    let from = start.max(last_cutoff.unwrap_or(start).saturating_sub(DELAY));
    let wire_head: i64 = sqlx::query_scalar(
        "SELECT coalesce(max(position),0) FROM press_observations WHERE universe=$1 AND epoch=$2",
    )
    .bind(u)
    .bind(e)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    for sql in [include_str!("project.sql"), include_str!("missions.sql")] {
        sqlx::query(sql)
            .bind(u)
            .bind(e)
            .bind(from)
            .bind(cutoff)
            .execute(&mut **tx)
            .await
            .map_err(db_error)?;
    }
    sqlx::query(include_str!("wire.sql"))
        .bind(u)
        .bind(e)
        .bind(from)
        .bind(cutoff)
        .bind(wire_head)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO press_evidence_releases
        (production,captured_at,cutoff,previous_cutoff,history_head,wire_head)
        VALUES ($1,$2,$3,$4,(SELECT coalesce(max(position),0) FROM press_history
            WHERE universe=$5 AND epoch=$6),$7) RETURNING id",
    )
    .bind(production)
    .bind(now)
    .bind(cutoff)
    .bind(previous.map_or(start, |d| d - DELAY))
    .bind(u)
    .bind(e)
    .bind(wire_head)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    sqlx::query(include_str!("release_digest.sql"))
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    refresh(tx, production, now).await?;
    Ok(())
}

pub(crate) async fn digest(tx: &mut Tx<'_>, production: Uuid) -> Result<Value, StoreError> {
    sqlx::query_scalar("SELECT jsonb_build_object('release',id,'version',version,
        'ordinary_through_ms',cutoff,'previous_through_ms',previous_cutoff,
        'retained_events',digest,'recent_gaps_in_hourly_player_samples',sample_gaps,
        'early_events',(SELECT count(DISTINCT event) FROM press_evidence_grants g
          JOIN press_records t ON t.id=g.tip AND t.revision=g.revision AND t.data->>'attribution'='Signed'
          WHERE g.release=r.id))
        FROM press_evidence_releases r WHERE production=$1")
        .bind(production).fetch_one(&mut **tx).await.map_err(db_error)
}

// Called under the production lock. Dated additions never move the ordinary
// high-water mark. Keep the grant beside each event, not in its payload.
async fn refresh(tx: &mut Tx<'_>, production: Uuid, now: i64) -> Result<(), StoreError> {
    let pending: Option<(Uuid, Uuid, Uuid, i64, i64)> = sqlx::query_as(
        "SELECT r.id,p.universe,p.epoch,r.cutoff,r.version FROM press_evidence_releases r
         JOIN press_production p ON p.id=r.production WHERE p.id=$1
           AND r.captured_at<=$2 AND $2<=p.deadline
           AND EXISTS(SELECT FROM press_records t WHERE t.universe=p.universe AND t.epoch=p.epoch
             AND t.kind='Tip' AND t.data->>'attribution'='Signed'
             AND t.data#>>'{attachment,payload,kind}'='Combat'
             AND t.at_ms>r.cutoff-172800000 AND t.at_ms<=$2
             AND (t.at_ms>r.refreshed_at OR r.refreshed_at<=$2-300000))",
    )
    .bind(production)
    .bind(now)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?;
    let Some((release, u, e, cutoff, version)) = pending else {
        return Ok(());
    };
    sqlx::query(include_str!("missions.sql"))
        .bind(u)
        .bind(e)
        .bind(cutoff + 1)
        .bind(now)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    let granted = sqlx::query(include_str!("grants.sql"))
        .bind(u)
        .bind(e)
        .bind(now)
        .bind(cutoff)
        .bind(release)
        .bind(version + 1)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    sqlx::query(
        "UPDATE press_evidence_releases SET refreshed_at=$2,version=version+$3 WHERE id=$1",
    )
    .bind(release)
    .bind(now)
    .bind(i64::from(granted.rows_affected() > 0))
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}

pub(crate) async fn validate(
    tx: &mut Tx<'_>,
    production: Uuid,
    articles: &[ArticleDraft],
) -> Result<(), StoreError> {
    let ids = |kind: &str| {
        articles
            .iter()
            .flat_map(|a| &a.sources)
            .filter(|s| s.kind == kind)
            .map(|s| s.id)
            .collect::<Vec<_>>()
    };
    let blocked: bool = sqlx::query_scalar(include_str!("validate.sql"))
        .bind(production)
        .bind(ids("Observation"))
        .bind(ids("History"))
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)?;
    if blocked {
        return Err(StoreError::PressFiling("A source is outside this edition's evidence release. Reopen it in query_history or search_observations, or hold the story.".into()));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Filters {
    sql: String,
    kinds: Option<Vec<String>>,
    from_ms: Option<i64>,
    until_ms: Option<i64>,
    player: Option<Uuid>,
    flight: Option<Uuid>,
    place: Option<String>,
}

pub(crate) async fn query(
    tx: &mut Tx<'_>,
    production: Uuid,
    now: i64,
    args: &Value,
) -> Result<Value, StoreError> {
    let q: Filters = serde_json::from_value(args.clone())
        .map_err(|e| StoreError::PressFiling(format!("query_history: {e}")))?;
    refresh(tx, production, now).await?;
    let mut info = digest(tx, production).await?;
    if q.sql.trim().is_empty() {
        info["guide"] = json!(
            "Retained history only. Missing rows, including periods before coverage, do not establish absence. Use kinds (exact names), player (actor UUID), flight (UUID), place (g:s:p), from_ms inclusive and until_ms exclusive to load <=20,000 events into local SQLite. Query events(id,kind,at_ms,player,flight,place,tip,facts,utc), players(id,name,bot,retired). Use facts->>'item' or json_extract(facts,'$.mission'). Join flight to trace Launch to outcome; orders and completions share facts.order. Mission and order resource values are in millionths. Public observations use whole units. A non-null tip is the signed grant for private verification only. Cite id as History, never print source IDs, live tactics or future routes."
        );
        return Ok(info);
    }
    let events: Vec<super::analysis::Event> = sqlx::query_as(include_str!("slice.sql"))
        .bind(production)
        .bind(now)
        .bind(q.kinds)
        .bind(q.from_ms)
        .bind(q.until_ms)
        .bind(q.player)
        .bind(q.flight)
        .bind(q.place)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?;
    let players = sqlx::query_as(include_str!("players.sql"))
        .bind(production)
        .bind(now)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?;
    let result = tokio::task::spawn_blocking(move || super::analysis::run(&q.sql, events, players))
        .await
        .map_err(|_| StoreError::CorruptData)??;
    info.as_object_mut()
        .expect("release metadata")
        .remove("retained_events");
    info["query"] = result;
    Ok(info)
}
