use super::*;
use orbit_application::newspaper::{ArticleDraft, EditionDraft, PressFigure};
use std::collections::HashSet;

const TARGET_STORIES: usize = 3;

/// None means there was no editorial review. An empty list means the edit
/// began but no copy was accepted. A short layout keeps its original order.
pub(super) async fn retained_layout(
    tx: &mut Tx<'_>,
    production: Uuid,
) -> Result<Option<Vec<Uuid>>, StoreError> {
    let retained: Option<sqlx::types::Json<Vec<Uuid>>> = sqlx::query_scalar(
        "SELECT COALESCE((
            SELECT r.result->'retained' FROM press_tool_receipts r
            WHERE r.turn_id=t.id AND r.tool='select_for_edition' AND r.result ? 'retained'
         ), '[]'::jsonb)
         FROM press_turns t WHERE t.production=$1 AND t.cause='edit'
         AND (jsonb_array_length(t.history)>1 OR t.pending IS NOT NULL OR
              EXISTS(SELECT 1 FROM press_tool_receipts r WHERE r.turn_id=t.id))",
    )
    .bind(production)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(retained.map(|ids| ids.0))
}

pub(super) async fn select(
    tx: &mut Tx<'_>,
    t: &Turn,
    args: &Value,
    now: i64,
) -> Result<Value, StoreError> {
    let ids: Vec<Uuid> =
        serde_json::from_value(args["articles"].clone()).map_err(|_| StoreError::Conflict)?;
    if ids.len() > 12 || ids.iter().collect::<HashSet<_>>().len() != ids.len() {
        return Err(StoreError::Conflict);
    }
    // Serialize the selection and its retained-layout receipt with the
    // emergency printer, even on a short layout that only commissions desks.
    sqlx::query("SELECT id FROM press_production WHERE id=$1 AND NOT published AND selection IS NULL FOR UPDATE")
        .bind(t.production).fetch_optional(&mut **tx).await.map_err(db_error)?
        .ok_or(StoreError::StaleClaim)?;
    let accepted: Vec<(String, String)> = sqlx::query_as(
        "SELECT s.desk,c.copy->>'headline' FROM press_filed_copy c
         JOIN press_turns t ON t.id=c.turn_id JOIN press_staff s ON s.id=t.staff
         WHERE t.production=$1 AND c.id=ANY($2) ORDER BY array_position($2,c.id)",
    )
    .bind(t.production)
    .bind(&ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    if accepted.len() != ids.len() {
        return Err(StoreError::NotFound);
    }
    feedback::check_selection(tx, t, args, &ids, now.min(t.deadline)).await?;
    if accepted.len() < TARGET_STORIES && commission_missing(tx, t, &accepted, now).await? {
        return Ok(json!({"completed":true,"retained":ids,"recommissioned":true}));
    }
    sqlx::query("UPDATE press_production SET selection=$2 WHERE id=$1")
        .bind(t.production)
        .bind(&ids)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(json!({"completed":true,"selected":ids,"deadline":t.deadline}))
}

/// An editor can cut overlapping or weak copy. Give the uncovered desks a
/// single, focused second commission. Its final edit waits for those filings
/// through the same claim predicate as the first edit.
async fn commission_missing(
    tx: &mut Tx<'_>,
    t: &Turn,
    accepted: &[(String, String)],
    now: i64,
) -> Result<bool, StoreError> {
    let planned: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM press_turns WHERE production=$1 AND cause='layout:final')",
    )
    .bind(t.production)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    if planned {
        return Ok(false);
    }
    let headlines = accepted
        .iter()
        .map(|(_, headline)| headline)
        .collect::<Vec<_>>();
    let desks = accepted
        .iter()
        .map(|(desk, _)| desk.clone())
        .collect::<Vec<_>>();
    let remaining = (TARGET_STORIES - accepted.len()) as i64;
    let reporters:Vec<(Uuid,String,String)>=sqlx::query_as(
        "SELECT s.id,s.desk,coalesce(original.assignment,'Find a sourced story on your beat.')
         FROM press_staff s LEFT JOIN press_turns original ON original.production=$1 AND original.cause='desk:'||s.desk
         WHERE s.universe=$2 AND s.epoch=$3 AND s.dismissed_at IS NULL AND s.desk<>'editor'
         AND s.desk<>ALL($4) ORDER BY s.desk LIMIT $5")
        .bind(t.production).bind(t.universe).bind(t.epoch).bind(&desks).bind(remaining)
        .fetch_all(&mut **tx).await.map_err(db_error)?;
    for (staff, desk, original) in reporters {
        let reserve = match desk.as_str() {
            "community" => {
                "Find a classified or signed player tip worth introducing to readers. What can a reader actually offer or ask for?"
            }
            "diplomacy" => {
                "Profile an alliance from public evidence. What does its standing or stated membership policy tell an unaffiliated pilot?"
            }
            _ => {
                "Find a shipbuilding milestone or changes in public standings. What might a new ship or a surprising mover mean for your beat?"
            }
        };
        let assignment = format!(
            "The issue still needs a separate {desk} column. Your original lead was: {original} If the lead has already been taken, use this alternative: {reserve} Read one reliable source and file a compact piece on your subject now. Give your desk its own headline. The following headlines are already accepted and must not be rewritten: {}.",
            json!(headlines)
        );
        enqueue(
            tx,
            t.production,
            staff,
            "followup",
            &format!("layout:{desk}"),
            &assignment,
            now,
        )
        .await?;
    }
    let assignment = format!(
        "This is the final layout. Retain the publishable stories from the first edit and consider the additional columns. The first edit retained these headlines: {}. Select at least three distinct stories when available. Never fill space by selecting duplicate treatments.",
        json!(headlines)
    );
    enqueue(
        tx,
        t.production,
        t.staff,
        "edit",
        "layout:final",
        &assignment,
        now,
    )
    .await?;
    Ok(true)
}

pub(super) fn filing_problem(error: StoreError, detail: &str) -> StoreError {
    match error {
        StoreError::NotFound | StoreError::Conflict => StoreError::PressFiling(detail.into()),
        other => other,
    }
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
                .bind(t.id).bind(source.id.to_string()).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or_else(|| StoreError::PressFiling(format!("Lookup {} did not come from look_up_universe in this turn. Use an exact returned Lookup or an Observation from search_observations.",source.id)))?;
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
    super::copy::check_observed_times(tx, t, draft).await?;
    crate::newspaper::check_article(
        tx,
        UniverseId(t.universe),
        Epoch(t.epoch),
        t.history
            .pointer("/0/press_at")
            .and_then(Value::as_i64)
            .unwrap_or(t.deadline)
            .min(t.deadline),
        draft,
        filing_problem,
    )
    .await?;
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
        let mut articles = load_filed(&mut tx, t.production, Some(&selected)).await?;
        if articles.len() != selected.len() {
            return Err(StoreError::CorruptData);
        }
        // The editor has already had an opportunity to commission missing beats.
        // If no recent source supports a reserve brief, keep the issue short.
        super::briefs::finish_short_issue(
            &mut tx,
            UniverseId(t.universe),
            Epoch(t.epoch),
            t.deadline,
            &mut articles,
        )
        .await?;
        assemble_and_print(
            &mut tx,
            UniverseId(t.universe),
            Epoch(t.epoch),
            t.deadline,
            articles,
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

async fn load_filed(
    tx: &mut Tx<'_>,
    production: Uuid,
    selection: Option<&[Uuid]>,
) -> Result<Vec<ArticleDraft>, StoreError> {
    let rows: Vec<(Uuid, Value)> = sqlx::query_as(
        "SELECT t.staff,c.copy FROM press_filed_copy c JOIN press_turns t ON t.id=c.turn_id
        WHERE t.production=$1 AND ($2::uuid[] IS NULL OR c.id=ANY($2))
        ORDER BY array_position($2,c.id),t.available_at,t.cause LIMIT 12",
    )
    .bind(production)
    .bind(selection)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    rows.into_iter()
        .map(|(staff, copy)| {
            let mut draft: ArticleDraft =
                serde_json::from_value(copy).map_err(|_| StoreError::CorruptData)?;
            draft.author_id = Some(staff);
            Ok(draft)
        })
        .collect()
}

#[derive(sqlx::FromRow)]
struct PersonnelChange {
    former: Uuid,
    successor: Uuid,
    former_byline: String,
    successor_byline: String,
    desk: String,
    public_reason: Option<String>,
}
impl PersonnelChange {
    fn announcement(&self) -> String {
        let mut s = format!(
            "M. Vell dismissed {} from the {} desk. {} takes over the beat.",
            self.former_byline, self.desk, self.successor_byline
        );
        if let Some(reason) = &self.public_reason {
            s.push(' ');
            s.push_str(reason);
        }
        s
    }
}
async fn assemble_and_print(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    deadline: i64,
    mut articles: Vec<ArticleDraft>,
) -> Result<(), StoreError> {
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
            author_id:None, byline:"The Census Desk".into(),section:"Universe almanac".into(),
            headline:format!("{name} at noon"),dek:"The daily census from the public galaxy register.".into(),
            body:format!("At press time the register counts {planets} planets and {moons} moons. Across the universe, {players} registered players share the map, with {alliances} alliances on the rolls."),
            image:None,
            corrects:None,sources:vec![],quotes:vec![]
        });
    }
    // A dismissal has a public, attributable personnel record even when the
    // editor made the change after reporters had already filed their copy.
    let changes:Vec<PersonnelChange>=sqlx::query_as("SELECT s.id AS former, n.id AS successor, s.byline AS former_byline,
        n.byline AS successor_byline,s.desk,r.result->>'public_reason' AS public_reason
        FROM press_tool_receipts r JOIN press_turns t ON t.id=r.turn_id JOIN press_production p ON p.id=t.production
        JOIN press_staff s ON s.id::text=r.result->>'dismissed' AND s.universe=p.universe AND s.epoch=p.epoch
        JOIN press_staff n ON n.id::text=r.result->>'successor' AND n.universe=p.universe AND n.epoch=p.epoch
        WHERE p.universe=$1 AND p.epoch=$2 AND p.deadline=$3 AND r.tool='dismiss_staff'
        ORDER BY s.dismissed_at,s.desk,s.id")
        .bind(u.0).bind(e.0).bind(deadline).fetch_all(&mut **tx).await.map_err(db_error)?;
    let first_notice = articles.len();
    const CHANGES_PER_NOTICE: usize = 8;
    for group in changes.chunks(CHANGES_PER_NOTICE) {
        let body = group
            .iter()
            .map(PersonnelChange::announcement)
            .collect::<Vec<_>>()
            .join("\n\n");
        articles.push(ArticleDraft {
            author_id: None,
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
    let (edition, created) = crate::newspaper::print_edition(
        tx,
        u,
        e,
        deadline,
        EditionDraft {
            masthead: format!("The {name} Record"),
            articles,
            figures,
        },
    )
    .await?;
    if !created {
        return Ok(());
    }
    for (article, group) in edition.articles[first_notice..]
        .iter()
        .zip(changes.chunks(CHANGES_PER_NOTICE))
    {
        for change in group {
            sqlx::query("INSERT INTO press_published_personnel(former,successor,clipping,public_reason) VALUES ($1,$2,$3,$4) ON CONFLICT(former) DO NOTHING")
                .bind(change.former).bind(change.successor).bind(article.id).bind(&change.public_reason).execute(&mut **tx).await.map_err(db_error)?;
        }
    }
    Ok(())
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
        let selection = match selection {
            Some(ids) => ids,
            None => {
                let retained = retained_layout(&mut tx, production).await?;
                feedback::cleared_fallback(&mut tx, production, retained.as_deref(), deadline)
                    .await?
            }
        };
        let articles = load_filed(&mut tx, production, Some(&selection)).await?;
        assemble_and_print(&mut tx, u, Epoch(epoch), deadline, articles).await?;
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
