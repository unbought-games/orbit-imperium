//! The wire desk can close a short issue with verified briefs. Each brief
//! covers one subject from a recent public observation and keeps its citation.
use super::*;
use orbit_application::{ArticleDraft, SourceRef};

pub(super) async fn finish_short_issue(
    tx: &mut Tx<'_>,
    universe: UniverseId,
    epoch: Epoch,
    deadline: i64,
    articles: &mut Vec<ArticleDraft>,
) -> Result<(), StoreError> {
    if articles.len() >= 3 {
        return Ok(());
    }
    let cited: Vec<Uuid> = articles
        .iter()
        .flat_map(|a| a.sources.iter())
        .filter(|source| source.kind == "Observation")
        .map(|source| source.id)
        .collect();
    let observations: Vec<(Uuid, String, Value, String)> = sqlx::query_as(
        "SELECT DISTINCT ON (kind) id,kind,facts,
            to_char(to_timestamp(observed_at/1000.0) AT TIME ZONE 'UTC','Mon DD, HH24:MI') AS sampled
         FROM press_observations o
         WHERE o.universe=$1 AND o.epoch=$2 AND o.recorded_at<=$3 AND o.observed_at BETWEEN $3-$4 AND $3
           AND kind IN ('player_totals','planet_totals','combat_totals','alliance_totals')
           AND NOT EXISTS(SELECT 1 FROM press_observations used WHERE used.id=ANY($5) AND used.kind=o.kind)
         ORDER BY kind,observed_at DESC,position DESC")
        .bind(universe.0).bind(epoch.0).bind(deadline).bind(DAY_MS).bind(&cited)
        .fetch_all(&mut **tx).await.map_err(db_error)?;
    for (id, kind, facts, sampled) in observations {
        let Some((section, headline, body)) = dispatch(&kind, &facts, &sampled) else {
            continue;
        };
        articles.push(ArticleDraft {
            author_id: None,
            byline: "The Census Desk".to_owned(),
            section: section.into(),
            headline,
            body,
            dek: String::new(),
            image: None,
            corrects: None,
            quotes: vec![],
            sources: vec![SourceRef {
                kind: "Observation".into(),
                id,
            }],
        });
        if articles.len() == 3 {
            break;
        }
    }
    Ok(())
}

fn dispatch(kind: &str, facts: &Value, sampled: &str) -> Option<(&'static str, String, String)> {
    let (section, title, body) = match kind {
        "player_totals" => {
            let players = facts["players"].as_u64()?;
            let points = facts["total_displayed_points"]
                .as_str()?
                .parse::<u128>()
                .ok()?;
            (
                "Scoreboard",
                format!("{points} points on the public scoreboard"),
                format!(
                    "Across {players} entries, the public standings added up to {points} displayed points when sampled at {sampled} UTC. That tally values completed assets at the catalog price. Even a cargo hold packed to the doors contributes nothing to it."
                ),
            )
        }
        "planet_totals" => {
            let planets = facts["planets"].as_u64()?;
            (
                "Gazetteer",
                "A count of the dots on the map".into(),
                format!(
                    "The public planet register listed {planets} planets at {sampled} UTC. The register counts each settled planet once; moons orbit their entries as separate bodies. Two planets in the same system earn two dots on this map."
                ),
            )
        }
        "alliance_totals" => {
            let alliances = facts["alliances"].as_u64()?;
            let players = facts["players"].as_u64()?;
            (
                "Alliance register",
                "The field on the alliance table".into(),
                format!(
                    "The standings office recorded {alliances} alliances and {players} individual players in its {sampled} UTC count. An alliance climbs on its members’ combined points. The average column tells a very different story about how much each member brings to the table."
                ),
            )
        }
        "combat_totals" => {
            let battles = facts["battles"].as_u64()?;
            let raids = facts["successful_raids"].as_u64()?;
            let clashes = facts["opposing_alliance_battles"].as_u64()?;
            (
                "Battle register",
                "The completed-day battle ledger".into(),
                format!(
                    "The completed-day register released at {sampled} UTC counts {battles} battles, including {raids} successful raids. Opposing alliance forces met in {clashes} of the battles. The ledger declines to award anybody the last word."
                ),
            )
        }
        _ => return None,
    };
    Some((section, title, body))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scoreboard_brief_uses_recorded_counts_and_sample_time() {
        let (_, title, body) = dispatch(
            "player_totals",
            &json!({"players":17,"total_displayed_points":"47222"}),
            "Nov 30, 11:00",
        )
        .unwrap();
        assert!(title.contains("47222"));
        assert!(body.contains("17 entries") && body.contains("Nov 30, 11:00 UTC"));
        assert!(dispatch("player_totals", &json!({"players":17}), "Nov 30, 11:00").is_none());
    }
}
