use super::*;
use orbit_application::newspaper::{ArticleDraft, EditionDraft, PressFigure};
use sqlx::Acquire;
use std::collections::HashSet;

pub(super) async fn select(
    tx: &mut Tx<'_>,
    t: &Turn,
    args: &Value,
    now: i64,
) -> Result<Value, StoreError> {
    let ids: Vec<Uuid> = tools::arguments("articles", &args["articles"])?;
    if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
        return Err(StoreError::PressFiling(
            "Place each story in the lineup once.".into(),
        ));
    }
    let found:i64=sqlx::query_scalar("SELECT count(*) FROM press_filed_copy c JOIN press_turns t ON t.id=c.author_turn_id WHERE t.production=$1 AND c.id=ANY($2) AND c.filed_at<=$3")
        .bind(t.production).bind(&ids).bind(now).fetch_one(&mut **tx).await.map_err(db_error)?;
    if found != ids.len() as i64 {
        return Err(StoreError::PressFiling(
            "Select draft IDs filed for this edition.".into(),
        ));
    }
    let masthead = args
        .get("masthead")
        .map(|v| {
            v.as_str()
                .filter(|s| orbit_application::readable_public_text(s))
                .ok_or_else(|| {
                    StoreError::PressFiling("masthead must contain readable text.".into())
                })
        })
        .transpose()?;
    let figures: Option<Vec<PressFigure>> = args
        .get("figures")
        .map(|v| tools::arguments("figures", v))
        .transpose()?;
    if figures.iter().flatten().any(|f| {
        !orbit_application::readable_public_text(&f.label)
            || !orbit_application::readable_public_text(&f.value)
    }) {
        return Err(StoreError::PressFiling(
            "Each figure needs a readable label and value.".into(),
        ));
    }
    let saved=sqlx::query("UPDATE press_production SET selection=$2,masthead=coalesce($3,masthead),figures=coalesce($4,figures)
        WHERE id=$1 AND NOT published AND NOT missed")
        .bind(t.production).bind(&ids).bind(masthead).bind(figures.map(sqlx::types::Json))
        .execute(&mut **tx).await.map_err(db_error)?;
    if saved.rows_affected() != 1 {
        return Err(StoreError::StaleClaim);
    }
    if t.generation.is_some() {
        let approved = fingerprints(tx, t.production, &ids).await?;
        let reviewed:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM press_tool_receipts r WHERE r.turn_id=$1 AND r.tool='list_copy' AND NOT EXISTS(
            SELECT FROM press_filed_copy c WHERE c.id=ANY($2) AND NOT EXISTS(SELECT FROM jsonb_array_elements(r.result) item
            WHERE item->>'id'=c.id::text AND item->'article'=c.copy AND (item->>'revision')::int=c.revision)))")
            .bind(t.id).bind(&ids).fetch_one(&mut **tx).await.map_err(db_error)?;
        if !reviewed {
            return Err(StoreError::PressFiling(
                "Read list_copy again before approving the current revisions.".into(),
            ));
        }
        sqlx::query("UPDATE press_production SET approval=$2 WHERE id=$1")
            .bind(t.production)
            .bind(approved)
            .execute(&mut **tx)
            .await
            .map_err(db_error)?;
    }
    Ok(json!({"selected":ids,"deadline":t.deadline}))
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
    now: i64,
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
        now.min(t.deadline),
        draft,
        filing_problem,
    )
    .await?;
    Ok(())
}

async fn load_filed(
    tx: &mut Tx<'_>,
    production: Uuid,
    selection: &[Uuid],
) -> Result<Vec<ArticleDraft>, StoreError> {
    let rows: Vec<(Uuid, Value)> = sqlx::query_as(
        "SELECT t.staff,c.copy FROM press_filed_copy c JOIN press_turns t ON t.id=c.author_turn_id
        WHERE t.production=$1 AND c.id=ANY($2)
        ORDER BY array_position($2,c.id)",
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

async fn assemble_and_print(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    deadline: i64,
    articles: Vec<ArticleDraft>,
    masthead: Option<String>,
    figure_override: Option<sqlx::types::Json<Vec<PressFigure>>>,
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
    let (edition, created) = crate::newspaper::print_edition(
        tx,
        u,
        e,
        deadline,
        EditionDraft {
            masthead: masthead.unwrap_or_else(|| format!("The {name} Record")),
            articles,
            figures: figure_override.map(|f| f.0).unwrap_or(figures),
        },
    )
    .await?;
    if !created {
        return Ok(());
    }
    // The editor may choose a dismissal notice like any other filing.
    // Public personnel links become visible only if its draft was printed.
    let clippings: Vec<Uuid> = edition.articles.iter().map(|a| a.id).collect();
    sqlx::query("INSERT INTO press_published_personnel(former,successor,clipping,public_reason)
        SELECT (r.result->>'dismissed')::uuid,(r.result->>'successor')::uuid,c.id,r.result->>'public_reason'
        FROM press_production p JOIN press_turns t ON t.production=p.id
        JOIN press_tool_receipts r ON r.turn_id=t.id AND r.tool='dismiss_staff'
        JOIN unnest($4::uuid[]) WITH ORDINALITY c(id,pos) ON p.selection[c.pos::int]::text=r.result->>'notice_copy'
        WHERE p.universe=$1 AND p.epoch=$2 AND p.deadline=$3 ON CONFLICT(former) DO NOTHING")
        .bind(u.0).bind(e.0).bind(deadline).bind(clippings).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

#[derive(FromRow)]
struct ClosingEdition {
    id: Uuid,
    epoch: Uuid,
    deadline: i64,
    selection: Option<Vec<Uuid>>,
    masthead: Option<String>,
    figures: Option<Value>,
}

fn invalid_copy(error: &StoreError) -> bool {
    matches!(
        error,
        StoreError::CorruptData
            | StoreError::NotFound
            | StoreError::Conflict
            | StoreError::PressFiling(_)
    )
}

impl ClosingEdition {
    /// All clipping rows, notices and art jobs commit together. A bad archive
    /// record must not leave half an edition on failure.
    async fn print(&self, tx: &mut Tx<'_>, u: UniverseId, ids: &[Uuid]) -> Result<(), StoreError> {
        let mut printing = tx.begin().await.map_err(db_error)?;
        let result = async {
            let articles = load_filed(&mut printing, self.id, ids).await?;
            crate::press_evidence::release::validate(&mut printing, self.id, &articles).await?;
            if articles.len() != ids.len() {
                return Err(StoreError::CorruptData);
            }
            let figures = self
                .figures
                .clone()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|_| StoreError::CorruptData)?;
            assemble_and_print(
                &mut printing,
                u,
                Epoch(self.epoch),
                self.deadline,
                articles,
                self.masthead.clone(),
                figures,
            )
            .await
        }
        .await;
        if let Err(error) = result {
            printing.rollback().await.map_err(db_error)?;
            return Err(error);
        }
        printing.commit().await.map_err(db_error)
    }

    async fn close(
        &self,
        tx: &mut Tx<'_>,
        u: UniverseId,
    ) -> Result<(bool, Option<Value>), StoreError> {
        let selected = self.selection.as_deref().unwrap_or_default();
        if selected.is_empty() {
            return Ok((false, Some(json!({"reason":"empty_lineup"}))));
        }
        match self.print(tx, u, selected).await {
            Ok(()) => return Ok((true, None)),
            Err(error) if !invalid_copy(&error) => return Err(error),
            Err(_) => {}
        }
        // On a rejected print only, find malformed historical drafts or
        // withdrawn sources. Keep everything else in the editor's saved order.
        let mut usable = Vec::new();
        let mut dropped = Vec::new();
        for id in selected {
            let validation = async {
                let mut drafts = load_filed(tx, self.id, std::slice::from_ref(id)).await?;
                let draft = drafts.last_mut().ok_or(StoreError::NotFound)?;
                crate::newspaper::prepare_print_article(
                    tx,
                    u,
                    Epoch(self.epoch),
                    self.deadline,
                    draft,
                )
                .await?;
                Ok::<(), StoreError>(())
            }
            .await;
            match validation {
                Ok(()) => usable.push(*id),
                Err(error) if invalid_copy(&error) => {
                    dropped.push(json!({"draft":id,"reason":error.to_string()}))
                }
                Err(error) => return Err(error),
            }
        }
        if !dropped.is_empty() && !usable.is_empty() {
            // Art placement uses the order of the filings actually printed.
            // Keep the originally saved order in the closing record.
            sqlx::query("UPDATE press_production SET selection=$2 WHERE id=$1")
                .bind(self.id)
                .bind(&usable)
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
            match self.print(tx, u, &usable).await {
                Ok(()) => {
                    return Ok((
                        true,
                        Some(
                            json!({"reason":"omitted_invalid_copy","saved_lineup":selected,"omitted":dropped}),
                        ),
                    ));
                }
                Err(error) if !invalid_copy(&error) => return Err(error),
                Err(_) => {}
            }
        }
        Ok((
            false,
            Some(json!({"reason":"invalid_edition","saved_lineup":selected,"omitted":dropped})),
        ))
    }
}

impl PgStore {
    /// Close the oldest due issue under the same production lock as lineup
    /// changes. Another replica or a resumed writer cannot alter a closed issue.
    pub async fn press_close_due(&self, u: UniverseId, now: i64) -> Result<bool, StoreError> {
        let mut tx = self.worker_pool()?.begin().await.map_err(db_error)?;
        let issue = sqlx::query_as::<_, ClosingEdition>(
            "SELECT p.id,p.epoch,p.deadline,p.selection,p.masthead,p.figures
            FROM press_production p JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch
            WHERE p.universe=$1 AND p.deadline<=$2 AND p.generation IS NULL AND NOT p.superseded AND NOT p.published AND NOT p.missed
            ORDER BY p.deadline LIMIT 1 FOR UPDATE OF p",
        )
        .bind(u.0)
        .bind(now)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?;
        let Some(issue) = issue else {
            return Ok(false);
        };
        let (published, detail) = issue.close(&mut tx, u).await?;
        sqlx::query(
            "UPDATE press_production SET published=$2,missed=NOT $2,close_detail=$3 WHERE id=$1",
        )
        .bind(issue.id)
        .bind(published)
        .bind(detail)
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
// Proof approval is a snapshot, never a pointer to whatever the writer files next.
async fn fingerprints(tx: &mut Tx<'_>, id: Uuid, ids: &[Uuid]) -> Result<Value, StoreError> {
    let rows:Vec<(Uuid,i32,Value)>=sqlx::query_as("SELECT c.id,c.revision,c.copy FROM press_filed_copy c JOIN press_turns t ON t.id=c.author_turn_id
        WHERE t.production=$1 AND c.id=ANY($2) ORDER BY array_position($2,c.id)")
        .bind(id).bind(ids).fetch_all(&mut **tx).await.map_err(db_error)?;
    use sha2::{Digest, Sha256};
    Ok(Value::Array(rows.into_iter().map(|(draft,rev,copy)|json!({"draft":draft,"revision":rev,"sha256":format!("{:x}",Sha256::digest(copy.to_string().as_bytes()))})).collect()))
}

pub(super) async fn close_authorized(
    tx: &mut Tx<'_>,
    u: UniverseId,
    id: Uuid,
) -> Result<(), StoreError> {
    let issue=sqlx::query_as::<_,ClosingEdition>("SELECT id,epoch,deadline,selection,masthead,coalesce(figures,'[]'::jsonb) figures FROM press_production WHERE id=$1 AND generation IS NOT NULL AND NOT (published OR missed OR rehearsal OR superseded) FOR UPDATE")
        .bind(id).fetch_one(&mut **tx).await.map_err(db_error)?;
    let approval: Option<Value> =
        sqlx::query_scalar("SELECT approval FROM press_production WHERE id=$1")
            .bind(id)
            .fetch_one(&mut **tx)
            .await
            .map_err(db_error)?;
    let ids = issue.selection.as_deref().unwrap_or_default();
    let reason = if ids.is_empty() {
        Some("empty_lineup")
    } else if approval != Some(fingerprints(tx, id, ids).await?) {
        Some("unsigned_or_changed")
    } else {
        match issue.print(tx, u, ids).await {
            Ok(()) => None,
            Err(e) if invalid_copy(&e) => Some("verification_failed"),
            Err(e) => return Err(e),
        }
    };
    sqlx::query(
        "UPDATE press_production SET published=$2,missed=NOT $2,close_detail=$3 WHERE id=$1",
    )
    .bind(id)
    .bind(reason.is_none())
    .bind(reason.map(|r| json!({"reason":r})))
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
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
