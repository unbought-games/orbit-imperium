use super::*;
use orbit_application::{
    DailyStandings, PublicFeed, PublicObservation, PublicSource, RankingRoster,
};
use orbit_engine::{Inactivity, inactivity};
use serde_json::json;
use std::collections::BTreeMap;

pub(crate) async fn capture_publication(
    tx: &mut Tx<'_>,
    obs: &PublicObservation,
    feed: PublicFeed,
    recorded_at: i64,
) -> Result<(), StoreError> {
    let previous:Option<(i64,sqlx::types::Json<PublicSource>)>=sqlx::query_as(
        "SELECT sampled_at,source FROM public_feed_observations WHERE universe=$1 AND epoch=$2 AND feed=$3 AND boundary<$4 AND (feed<>'players' OR compact_players)")
        .bind(obs.universe.0).bind(obs.epoch.0).bind(feed.name()).bind(obs.boundary).fetch_optional(&mut **tx).await.map_err(db_error)?;
    let mut records = Vec::new();
    let key = |suffix: &str| format!("{}:{}:{suffix}", feed.name(), obs.boundary);
    let record = |suffix: &str, kind, facts| Record {
        key: key(suffix),
        kind,
        source: "Public universe feed",
        at: obs.sampled_at,
        facts,
    };
    match &obs.source {
        PublicSource::Players { players } => {
            sqlx::query(include_str!("digest.sql"))
                .bind(obs.universe.0)
                .bind(obs.epoch.0)
                .bind(recorded_at)
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
            // Closure is a public lifecycle fact. A private resolution or list of beneficiaries never enters the press archive.
            sqlx::query("INSERT INTO press_observations(universe,epoch,source_key,kind,source,observed_at,recorded_at,facts)
                SELECT universe,epoch,'closure:' || source,'campaign_reveal','Public campaign closure',closed_at,$3,jsonb_build_object('outcome',outcome,'closed_at',closed_at)
                FROM campaign_history WHERE universe=$1 AND epoch=$2 AND closed_at <= $3
                ON CONFLICT(universe,epoch,source_key) DO NOTHING")
                .bind(obs.universe.0).bind(obs.epoch.0).bind(recorded_at).execute(&mut **tx).await.map_err(db_error)?;
            let total = players
                .iter()
                .try_fold(0_i128, |sum, p| {
                    sum.checked_add(p.points.parse::<i128>().ok()?)
                })
                .ok_or(StoreError::CorruptData)?;
            records.push(record(
                "growth",
                "player_totals",
                json!({"players":players.len(),"total_displayed_points":total.to_string()}),
            ));
            if let Some((
                baseline_at,
                sqlx::types::Json(PublicSource::Players { players: before }),
            )) = previous
            {
                let by_id: BTreeMap<_, _> = before.iter().map(|p| (p.player_id, p)).collect();
                for p in players {
                    let prior = by_id.get(&p.player_id);
                    if prior.is_some_and(|old| old.points == p.points && old.rank == p.rank) {
                        continue;
                    }
                    records.push(record(
                        &p.player_id.to_string(),
                        "player_standing",
                        json!({
                            "player": p.player_id, "username": p.username,
                            "alliance": p.alliance.as_ref().map(|a| a.id), "rank": p.rank, "points": p.points,
                            "previous_rank": prior.map(|p| p.rank),
                            "previous_points": prior.map(|p| &p.points), "baseline_at": baseline_at
                        }),
                    ));
                }
            }
        }
        PublicSource::Planets { planets } => {
            records.push(record(
                "growth",
                "planet_totals",
                json!({"planets":planets.len()}),
            ));
            if let Some((
                baseline_at,
                sqlx::types::Json(PublicSource::Planets { planets: before }),
            )) = previous
            {
                let previous: BTreeMap<_, _> = before.iter().map(|b| (b.planet_id, b)).collect();
                let current: BTreeMap<_, _> = planets.iter().map(|b| (b.planet_id, b)).collect();
                for (id, b) in &current {
                    if !previous.contains_key(id) {
                        records.push(record(
                            &id.to_string(),
                            "planet_appeared",
                            json!({"body":id,"player":b.owner_player_id,
                            "name":b.name,"coordinates":b.coordinates,"baseline_at":baseline_at}),
                        ));
                    }
                }
                for (id, b) in previous {
                    if !current.contains_key(&id) {
                        records.push(record(
                            &id.to_string(),
                            "planet_disappeared",
                            json!({"body":id,"player":b.owner_player_id,
                            "name":b.name,"coordinates":b.coordinates,"baseline_at":baseline_at}),
                        ));
                    }
                }
            }
        }
    }
    save_records(tx, obs.universe, obs.epoch, recorded_at, &records).await
}

pub(crate) async fn capture_rankings(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    day: i64,
    at: i64,
    roster: &RankingRoster,
    oldest_presence: Option<i64>,
) -> Result<(), StoreError> {
    let previous:Option<(i64,sqlx::types::Json<DailyStandings>)>=sqlx::query_as("SELECT sampled_at,standings FROM ranking_daily_snapshots WHERE universe=$1 AND epoch=$2 AND day<$3 ORDER BY day DESC LIMIT 1")
        .bind(u.0).bind(e.0).bind(day).fetch_optional(&mut **tx).await.map_err(db_error)?;
    let mut records = vec![Record {
        key: format!("rankings:{day}:growth"),
        kind: "alliance_totals",
        source: "Daily standings",
        at,
        facts: json!({"alliances":roster.alliances.len(),"players":roster.players.len()}),
    }];
    if let Some((baseline_at, sqlx::types::Json(baseline))) = previous {
        let prior: BTreeMap<_, _> = baseline
            .alliances
            .iter()
            .map(|a| (a.id, (a.rank, (a.score_micro / 1_000_000_000).to_string())))
            .collect();
        for row in roster
            .alliance_rows(None)
            .map_err(|_| StoreError::CorruptData)?
        {
            let id = row.alliance.id;
            let old = prior.get(&id);
            if old.is_some_and(|(rank, points)| *rank == row.rank && points == &row.points) {
                continue;
            }
            records.push(Record {
                key: format!("rankings:{day}:alliance:{id}"),
                kind: "alliance_standing",
                source: "Daily standings",
                at,
                facts: json!({"alliance":id,"name":row.alliance.name,"tag":row.alliance.tag,
                    "rank":row.rank,"points":row.points,"previous_rank":old.map(|v|v.0),
                    "previous_points":old.map(|v|&v.1),"baseline_at":baseline_at}),
            });
        }
    }
    if oldest_presence.is_some_and(|last| {
        matches!(
            inactivity(last, at),
            Ok(Inactivity::Inactive7 | Inactivity::Inactive28)
        )
    }) {
        records.push(Record {
            key: "first:inactive".into(),
            kind: "first_inactive",
            source: "First sampled public Galaxy inactivity marker",
            at,
            facts: json!({"inactive_for_at_least_days": 7, "scope": "first recorded since coverage began"}),
        });
    }
    let now = crate::ordering::now(tx).await?;
    save_records(tx, u, e, now, &records).await
}

async fn save_records(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    now: i64,
    rows: &[Record],
) -> Result<(), StoreError> {
    // Keep the publication cost to one write for the changed public rows.
    let batch = rows
        .iter()
        .map(|r| json!({"key":r.key,"kind":r.kind,"source":r.source,"at":r.at,"facts":r.facts}))
        .collect::<Vec<_>>();
    sqlx::query("INSERT INTO press_observations(universe,epoch,source_key,kind,source,observed_at,recorded_at,facts)
        SELECT $1,$2,r.key,r.kind,r.source,r.at,$3,r.facts FROM jsonb_to_recordset($4) AS r(key text,kind text,source text,at bigint,facts jsonb)
        ORDER BY r.key ON CONFLICT(universe,epoch,source_key) DO NOTHING")
        .bind(u.0).bind(e.0).bind(now).bind(sqlx::types::Json(batch)).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}
