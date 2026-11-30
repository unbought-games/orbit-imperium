use super::*;
use orbit_application::newspaper::{ArticleDraft, EditionDraft, PressFigure, PressImage};
use std::collections::HashSet;

pub(super) async fn select(tx: &mut Tx<'_>, t: &Turn, args: &Value) -> Result<Value, StoreError> {
    let ids: Vec<Uuid> =
        serde_json::from_value(args["articles"].clone()).map_err(|_| StoreError::Conflict)?;
    if ids.is_empty() || ids.len() > 12 || ids.iter().collect::<HashSet<_>>().len() != ids.len() {
        return Err(StoreError::Conflict);
    }
    let count:i64=sqlx::query_scalar("SELECT count(*) FROM press_filed_copy c JOIN press_turns t ON t.id=c.turn_id WHERE t.production=$1 AND c.id=ANY($2)")
       .bind(t.production).bind(&ids).fetch_one(&mut **tx).await.map_err(db_error)?;
    if count != ids.len() as i64 {
        return Err(StoreError::NotFound);
    }
    sqlx::query("UPDATE press_production SET selection=$2 WHERE id=$1")
        .bind(t.production)
        .bind(&ids)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(json!({"completed":true,"selected":ids,"deadline":t.deadline}))
}

pub(super) async fn validate_copy(
    tx: &mut Tx<'_>,
    t: &Turn,
    draft: &mut ArticleDraft,
) -> Result<(), StoreError> {
    // Resolve cited current lookups to the exact public snapshot the reporter saw.
    for source in &mut draft.sources {
        if source.kind == "Lookup" {
            let fact:Value=sqlx::query_scalar("SELECT item FROM press_tool_receipts r CROSS JOIN LATERAL jsonb_array_elements(r.result->'results') item
                WHERE r.turn_id=$1 AND r.tool='look_up_universe' AND item->>'id'=$2 ORDER BY (item->>'observed_at')::bigint DESC LIMIT 1")
                .bind(t.id).bind(source.id.to_string()).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
            let at = fact["observed_at"]
                .as_i64()
                .ok_or(StoreError::CorruptData)?;
            source.id=sqlx::query_scalar("INSERT INTO press_observations(universe,epoch,source_key,kind,source,observed_at,recorded_at,facts)
                 VALUES ($1,$2,$3,'public_lookup',$4,$5,$5,$6) ON CONFLICT(universe,epoch,source_key) DO UPDATE SET source_key=excluded.source_key RETURNING id")
                .bind(t.universe).bind(t.epoch).bind(format!("lookup:{}:{}:{}",source.id,at,fact["kind"]))
                .bind(fact["source"].as_str().ok_or(StoreError::CorruptData)?).bind(at).bind(&fact["facts"])
                .fetch_one(&mut **tx).await.map_err(db_error)?;
            source.kind = "Observation".into();
        }
    }
    crate::newspaper::check_article(tx, UniverseId(t.universe), Epoch(t.epoch), draft).await?;
    Ok(())
}

impl PgStore {
    pub async fn press_print(&self, t: &Turn, now: i64) -> Result<(), StoreError> {
        if t.purpose != "publish" || now < t.deadline {
            return Err(StoreError::Conflict);
        }
        let mut tx = self.worker_pool()?.begin().await.map_err(db_error)?;
        let selected:Vec<Uuid>=sqlx::query_scalar("SELECT selection FROM press_production p JOIN press_turns t ON t.production=p.id
            JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch WHERE t.lease_token=$1 AND t.lease_until>clock_timestamp()
            AND t.purpose='publish' AND NOT t.finished AND NOT p.published FOR UPDATE OF t,p")
            .bind(t.token).fetch_optional(&mut *tx).await.map_err(db_error)?.ok_or(StoreError::StaleClaim)?;
        let copies: Vec<Value> = sqlx::query_scalar(
            "SELECT copy FROM press_filed_copy WHERE id=ANY($1) ORDER BY array_position($1,id)",
        )
        .bind(&selected)
        .fetch_all(&mut *tx)
        .await
        .map_err(db_error)?;
        if copies.len() != selected.len() {
            return Err(StoreError::CorruptData);
        }
        let articles = copies
            .into_iter()
            .map(serde_json::from_value)
            .collect::<Result<Vec<ArticleDraft>, _>>()
            .map_err(|_| StoreError::CorruptData)?;
        let draft = assemble(
            &mut tx,
            UniverseId(t.universe),
            Epoch(t.epoch),
            t.deadline,
            articles,
        )
        .await?;
        crate::newspaper::print_edition(
            &mut tx,
            UniverseId(t.universe),
            Epoch(t.epoch),
            t.deadline,
            draft,
        )
        .await?;
        sqlx::query("UPDATE press_production SET published=true WHERE id=$1")
            .bind(t.production)
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        sqlx::query(
            "UPDATE press_turns SET finished=true,lease_token=NULL,lease_until=NULL WHERE id=$1",
        )
        .bind(t.id)
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)
    }
}

async fn assemble(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    deadline: i64,
    mut articles: Vec<ArticleDraft>,
) -> Result<EditionDraft, StoreError> {
    let (name, players, alliances, planets, moons): (Option<String>, i64, i64, i64, i64) =
        sqlx::query_as(
            "SELECT name,
       (SELECT count(*) FROM universe_memberships WHERE universe=$1),
       (SELECT count(*) FROM alliances WHERE universe=$1 AND epoch=$2),
       (SELECT count(*) FROM bodies WHERE universe=$1 AND kind='Planet'),
       (SELECT count(*) FROM moon_genesis WHERE universe=$1)
       FROM universes WHERE id=$1 AND epoch=$2",
        )
        .bind(u.0)
        .bind(e.0)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)?;
    let name = name.unwrap_or_else(|| "Universe".into());
    let prior: Option<sqlx::types::Json<Vec<PressFigure>>> = sqlx::query_scalar(
        "SELECT edition->'figures' FROM press_editions
        WHERE universe=$1 AND epoch=$2 AND closes_at<$3 ORDER BY closes_at DESC LIMIT 1",
    )
    .bind(u.0)
    .bind(e.0)
    .bind(deadline)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?;
    let figures = census_figures(
        [
            ("Players", players),
            ("Alliances", alliances),
            ("Planets", planets),
            ("Moons", moons),
        ],
        prior
            .as_ref()
            .map(|previous| previous.0.as_slice())
            .unwrap_or_default(),
    );
    if articles.is_empty() {
        articles.push(ArticleDraft{
            byline:"The Census Desk".into(),section:"Universe almanac".into(),
            headline:format!("{name} at noon"),dek:"The daily census from the public galaxy register.".into(),
            body:format!("At press time the register counts {planets} planets and {moons} moons. Across the universe, {players} registered players share the map, with {alliances} alliances on the rolls."),
            image:Some(PressImage{src:"/art/atlas/planet-01-640.webp".into(),alt:"An inhabited planet from orbit".into(),caption:"Archive illustration from the galaxy atlas.".into()}),
            corrects:None,sources:vec![],quotes:vec![]
        });
    }
    // A dismissal has a public, attributable personnel record even when the
    // editor made the change after reporters had already filed their copy.
    let changes:Vec<(String,String,String)>=sqlx::query_as("SELECT s.byline,r.result->>'byline',s.desk
        FROM press_tool_receipts r JOIN press_turns t ON t.id=r.turn_id JOIN press_production p ON p.id=t.production
        JOIN press_staff s ON s.id=(r.result->>'dismissed')::uuid
        WHERE p.universe=$1 AND p.epoch=$2 AND p.deadline=$3 AND r.tool='dismiss_staff'
        ORDER BY s.dismissed_at,s.desk,s.id LIMIT 12")
        .bind(u.0).bind(e.0).bind(deadline).fetch_all(&mut **tx).await.map_err(db_error)?;
    if !changes.is_empty() {
        let body = changes
            .into_iter()
            .map(|(former, next, desk)| {
                format!(
                    "M. Vell dismissed {former} from the {desk} desk. {next} takes over the beat."
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        articles.push(ArticleDraft {
            byline: "Office of the Editor".into(),
            section: "Personnel".into(),
            headline: "Changes at the Record".into(),
            dek: String::new(),
            body,
            image: None,
            corrects: None,
            sources: vec![],
            quotes: vec![],
        });
    }
    Ok(EditionDraft {
        masthead: format!("The {name} Record"),
        articles,
        figures,
    })
}

impl PgStore {
    pub async fn press_provider_held(&self) -> Result<bool, StoreError> {
        sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM press_provider_hold WHERE until_at>clock_timestamp())",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)
    }
    pub async fn press_hold_provider(&self, reason: &str, seconds: i32) -> Result<(), StoreError> {
        sqlx::query("INSERT INTO press_provider_hold(singleton,until_at,reason) VALUES(true,clock_timestamp()+make_interval(secs=>$2),$1)
            ON CONFLICT(singleton) DO UPDATE SET until_at=greatest(press_provider_hold.until_at,excluded.until_at),reason=excluded.reason")
            .bind(reason).bind(f64::from(seconds)).execute(&self.pool).await.map_err(db_error)?;
        Ok(())
    }
    pub async fn press_emergency_print(&self, u: UniverseId, now: i64) -> Result<bool, StoreError> {
        let deadline = edition_noon(now);
        if now < deadline {
            return Ok(false);
        }
        let mut tx = self.worker_pool()?.begin().await.map_err(db_error)?;
        let row:Option<(Uuid,Uuid,Option<Vec<Uuid>>)>=sqlx::query_as("SELECT p.id,p.epoch,p.selection FROM press_production p
            JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch WHERE p.universe=$1 AND p.deadline=$2 AND NOT p.published FOR UPDATE OF p")
            .bind(u.0).bind(deadline).fetch_optional(&mut *tx).await.map_err(db_error)?;
        let Some((production, epoch, selection)) = row else {
            return Ok(false);
        };
        let copies: Vec<Value> = sqlx::query_scalar(
            "SELECT c.copy FROM press_filed_copy c JOIN press_turns t ON t.id=c.turn_id
            WHERE t.production=$1 AND ($2::uuid[] IS NULL OR c.id=ANY($2))
            ORDER BY array_position($2,c.id),t.available_at,t.cause LIMIT 12",
        )
        .bind(production)
        .bind(selection)
        .fetch_all(&mut *tx)
        .await
        .map_err(db_error)?;
        let articles = copies
            .into_iter()
            .map(serde_json::from_value)
            .collect::<Result<Vec<ArticleDraft>, _>>()
            .map_err(|_| StoreError::CorruptData)?;
        let draft = assemble(&mut tx, u, Epoch(epoch), deadline, articles).await?;
        crate::newspaper::print_edition(&mut tx, u, Epoch(epoch), deadline, draft).await?;
        sqlx::query("UPDATE press_production SET published=true WHERE id=$1")
            .bind(production)
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        Ok(true)
    }
}

fn census_figures(counts: [(&str, i64); 4], previous: &[PressFigure]) -> Vec<PressFigure> {
    let mut figures = Vec::with_capacity(8);
    for (label, count) in counts {
        figures.push(PressFigure {
            label: label.into(),
            value: count.to_string(),
        });
        if let Some(prior) = previous
            .iter()
            .find(|f| f.label.eq_ignore_ascii_case(label))
            .and_then(|f| f.value.parse::<u64>().ok())
        {
            let change = i128::from(count) - i128::from(prior);
            figures.push(PressFigure {
                label: format!("{label} since last edition (net)"),
                value: format!("{change:+}"),
            });
        }
    }
    figures
}
#[cfg(test)]
mod census_tests {
    use super::*;
    #[test]
    fn changes_use_the_last_exact_total_across_more_than_two_editions() {
        let a = census_figures(
            [
                ("Players", 20),
                ("Alliances", 3),
                ("Planets", 33),
                ("Moons", 1),
            ],
            &[],
        );
        let b = census_figures(
            [
                ("Players", 22),
                ("Alliances", 2),
                ("Planets", 35),
                ("Moons", 1),
            ],
            &a,
        );
        let c = census_figures(
            [
                ("Players", 21),
                ("Alliances", 4),
                ("Planets", 36),
                ("Moons", 2),
            ],
            &b,
        );
        assert_eq!(a.len(), 4);
        assert_eq!(
            b.iter().map(|f| f.value.as_str()).collect::<Vec<_>>(),
            ["22", "+2", "2", "-1", "35", "+2", "1", "+0"]
        );
        assert_eq!((c[0].value.as_str(), c[1].value.as_str()), ("21", "-1"));
    }
}
