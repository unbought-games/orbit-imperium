use super::*;

pub(super) async fn references(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    at: i64,
    sources: &[SourceRef],
    diagnose: &impl Fn(StoreError, &str) -> StoreError,
) -> Result<Vec<(String, Uuid)>, StoreError> {
    // Only the publisher uses the private sender to deliver a notice. Notes and
    // worker-tool receipts never receive these identities.
    let mut publishable_letters = Vec::new();
    for (index, source) in sources.iter().enumerate() {
        let problem = |error, reason: &str| {
            diagnose(
                error,
                &format!("sources[{index}] ({} {}): {reason}", source.kind, source.id),
            )
        };
        if source.kind == "History" {
            let found:bool=sqlx::query_scalar("SELECT EXISTS(
                SELECT FROM press_history h JOIN press_production p ON p.universe=h.universe AND p.epoch=h.epoch
                JOIN press_evidence_releases r ON r.production=p.id
                JOIN press_activation a ON (a.universe,a.epoch,a.generation)=(p.universe,p.epoch,p.generation)
                WHERE h.universe=$1 AND h.epoch=$2 AND h.id=$3 AND r.captured_at<=$4 AND p.deadline>=$4
                AND NOT (p.superseded OR p.missed OR p.rehearsal) AND p.deadline>=a.first_deadline
                AND ((h.position<=r.history_head AND h.available_at<=r.cutoff)
                    OR EXISTS(SELECT FROM press_evidence_grants g JOIN press_records tip
                        ON tip.id=g.tip AND tip.revision=g.revision AND tip.universe=p.universe
                        AND tip.epoch=p.epoch AND tip.data->>'attribution'='Signed'
                        WHERE g.release=r.id AND g.event=h.id AND g.unlocked_at<=$4)))")
                .bind(u.0).bind(e.0).bind(source.id).bind(at).fetch_one(&mut **tx).await.map_err(db_error)?;
            if !found {
                return Err(problem(
                    StoreError::NotFound,
                    "History unavailable in this release.",
                ));
            }
        } else if source.kind == "Observation" {
            let found:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM press_observations WHERE universe=$1 AND epoch=$2 AND id=$3 AND observed_at<=$4 AND recorded_at<=$4)")
                .bind(u.0).bind(e.0).bind(source.id).bind(at).fetch_one(&mut **tx).await.map_err(db_error)?;
            if !found {
                return Err(problem(
                    StoreError::NotFound,
                    "Observation unavailable at the reporting time.",
                ));
            }
        } else if source.kind == "ReaderLetter" {
            let letter = sqlx::query_as(
                "SELECT l.body,s.player FROM press_reader_letters l
                 JOIN press_reader_letter_senders s ON s.letter=l.id
                 WHERE l.universe=$1 AND l.epoch=$2 AND l.id=$3 AND l.may_print AND l.at_ms<=$4",
            )
            .bind(u.0)
            .bind(e.0)
            .bind(source.id)
            .bind(at)
            .fetch_optional(&mut **tx)
            .await
            .map_err(db_error)?
            .ok_or_else(|| {
                problem(
                    StoreError::NotFound,
                    "Reader letter unavailable for print at the reporting time.",
                )
            })?;
            publishable_letters.push(letter);
        } else if source.kind == "Lookup" {
            return Err(problem(
                StoreError::Conflict,
                "A live Lookup is valid on filed copy. For a note or shared story, cite an Observation from search_observations or a newsroom record.",
            ));
        } else {
            let kind: DeskKind = serde_json::from_value(json!(source.kind)).map_err(|e| {
                problem(
                    StoreError::Conflict,
                    &format!("Unsupported source kind: {e}"),
                )
            })?;
            if record(tx, u, e, kind, source.id)
                .await
                .map_err(|e| problem(e, "No accessible newsroom record matches this kind and ID."))?
                .at
                > at
            {
                return Err(problem(
                    StoreError::NotFound,
                    "Source is later than the reporting time.",
                ));
            }
        }
    }
    Ok(publishable_letters)
}
async fn owned_note(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    staff: Uuid,
    id: Uuid,
    rev: i64,
    diagnose: &impl Fn(StoreError, &str) -> StoreError,
) -> Result<DeskRecord, StoreError> {
    let note = record(tx, u, e, DeskKind::Note, id).await?;
    if note.data["staff"] != json!(staff) {
        return Err(StoreError::NotFound);
    }
    if note.revision != rev {
        return Err(diagnose(
            StoreError::Conflict,
            &format!(
                "note revision {rev} is stale; current revision is {}.",
                note.revision
            ),
        ));
    }
    Ok(note)
}
pub(crate) async fn mutate(
    tx: &mut Tx<'_>,
    binding: (UniverseId, Epoch),
    staff: Uuid,
    command_id: Uuid,
    at: i64,
    action: DeskAction,
    diagnose: impl Fn(StoreError, &str) -> StoreError,
) -> Result<Uuid, StoreError> {
    let (u, e) = binding;
    scope(tx, u, e).await?;
    let op = Operation::new(u, e, staff, true, command_id, &action)?;
    if let Some(id) = op.replay(tx).await? {
        return Ok(id);
    }
    let byline:String=sqlx::query_scalar("SELECT byline FROM press_staff WHERE universe=$1 AND epoch=$2 AND id=$3 AND dismissed_at IS NULL FOR SHARE")
        .bind(u.0).bind(e.0).bind(staff).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
    let id = match action {
        DeskAction::OpenStory { title, handoff } => {
            if !orbit_application::readable_public_text(&title) {
                return Err(diagnose(
                    StoreError::Conflict,
                    "title must contain readable text without hidden control characters.",
                ));
            }
            if !orbit_application::readable_public_text(&handoff) {
                return Err(diagnose(
                    StoreError::Conflict,
                    "handoff must contain readable text without hidden control characters.",
                ));
            }
            insert(tx,u,e,DeskKind::Story,at,json!({"staff":staff,"byline":byline,"title":title,"handoff":handoff,"closed":false,"sources":[]})).await?
        }
        DeskAction::ReviseStory {
            story,
            revision,
            title,
            handoff,
            closed,
            sources,
        } => {
            if !orbit_application::readable_public_text(&title) {
                return Err(diagnose(
                    StoreError::Conflict,
                    "title must contain readable text without hidden control characters.",
                ));
            }
            if !orbit_application::readable_public_text(&handoff) {
                return Err(diagnose(
                    StoreError::Conflict,
                    "handoff must contain readable text without hidden control characters.",
                ));
            }
            references(tx, u, e, at, &sources, &diagnose).await?;
            let r = record(tx, u, e, DeskKind::Story, story)
                .await
                .map_err(|e| {
                    diagnose(
                        e,
                        &format!("story: no accessible Story record with ID {story}."),
                    )
                })?;
            revise(tx,&r,revision,at,json!({"staff":staff,"byline":byline,"title":title,"handoff":handoff,"closed":closed,"sources":sources}), &diagnose).await?;
            story
        }
        DeskAction::WriteNote {
            story,
            body,
            sources,
        } => {
            if !orbit_application::readable_public_text(&body) {
                return Err(diagnose(
                    StoreError::Conflict,
                    "body must contain readable text without hidden control characters.",
                ));
            }
            if let Some(id) = story {
                record(tx, u, e, DeskKind::Story, id).await.map_err(|e| {
                    diagnose(
                        e,
                        &format!("story: no accessible Story record with ID {id}."),
                    )
                })?;
            }
            references(tx, u, e, at, &sources, &diagnose).await?;
            insert(
                tx,
                u,
                e,
                DeskKind::Note,
                at,
                json!({"staff":staff,"byline":byline,"story":story,"body":body,"sources":sources}),
            )
            .await?
        }
        DeskAction::EditNote {
            note,
            revision,
            body,
            sources,
        } => {
            if !orbit_application::readable_public_text(&body) {
                return Err(diagnose(
                    StoreError::Conflict,
                    "body must contain readable text without hidden control characters.",
                ));
            }
            references(tx, u, e, at, &sources, &diagnose).await?;
            let r = owned_note(tx, u, e, staff, note, revision, &diagnose).await?;
            revise(tx,&r,revision,at,json!({"staff":staff,"byline":byline,"story":r.data["story"],"body":body,"sources":sources}), &diagnose).await?;
            note
        }
        DeskAction::DeleteNote { note, revision } => {
            owned_note(tx, u, e, staff, note, revision, &diagnose).await?;
            sqlx::query("DELETE FROM press_records WHERE id=$1")
                .bind(note)
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
            note
        }
        DeskAction::Ask {
            story,
            player,
            byline: requested,
            question,
            deadline,
        } => {
            // Legacy tool receipts above remain replayable. The old send path
            // is available only to isolated development fixtures without a live desk.
            let fixture: bool = sqlx::query_scalar(
                "SELECT development AND NOT EXISTS(
                SELECT FROM press_activation WHERE universe=$1 AND epoch=$2
            ) FROM universes WHERE id=$1",
            )
            .bind(u.0)
            .bind(e.0)
            .fetch_one(&mut **tx)
            .await
            .map_err(db_error)?;
            if !cfg!(feature = "test-support") || !fixture {
                return Err(diagnose(
                    StoreError::Conflict,
                    "Legacy delivery is disabled. Submit one proposal for editorial review.",
                ));
            }
            if !orbit_application::readable_public_text(&question) {
                return Err(diagnose(
                    StoreError::Conflict,
                    "question must contain readable text without hidden control characters.",
                ));
            }
            if requested != byline || deadline <= at {
                return Err(StoreError::Conflict);
            }
            record(tx, u, e, DeskKind::Story, story)
                .await
                .map_err(|e| {
                    diagnose(
                        e,
                        &format!("story: no accessible Story record with ID {story}."),
                    )
                })?;
            let name = player_name(tx, u, player).await.map_err(|e| {
                diagnose(
                    e,
                    &format!("player: no accessible player with ID {player}."),
                )
            })?;
            let id=insert(tx,u,e,DeskKind::Interview,at,json!({"staff":staff,"byline":byline,"story":story,"player":player,"player_name":name,"question":question,"deadline":deadline})).await?;
            notice(tx, u, e, player, id, "Interview", at).await?;
            id
        }
    };
    op.remember(tx, id).await?;
    Ok(id)
}
impl PgStore {
    pub async fn press_desk(
        &self,
        u: UniverseId,
        e: Epoch,
        staff: Uuid,
        command_id: Uuid,
        action: DeskAction,
    ) -> Result<Uuid, StoreError> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let at = now(&mut tx).await?;
        let id = mutate(&mut tx, (u, e), staff, command_id, at, action, |e, _| e).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(id)
    }
    pub async fn press_record(
        &self,
        u: UniverseId,
        e: Epoch,
        kind: DeskKind,
        id: Uuid,
    ) -> Result<DeskRecord, StoreError> {
        let mut tx = crate::snapshots::begin(self, &self.pool).await?;
        require_epoch(&mut tx, u, e).await?;
        record(&mut tx, u, e, kind, id).await
    }
    pub async fn press_search(
        &self,
        u: UniverseId,
        e: Epoch,
        filter: DeskSearch,
    ) -> Result<Vec<DeskRecord>, StoreError> {
        let mut tx = crate::snapshots::begin(self, &self.pool).await?;
        require_epoch(&mut tx, u, e).await?;
        search(&mut tx, u, e, filter).await
    }
}
async fn require_epoch(tx: &mut Tx<'_>, u: UniverseId, e: Epoch) -> Result<(), StoreError> {
    let epoch: Option<Uuid> = sqlx::query_scalar("SELECT epoch FROM universes WHERE id=$1")
        .bind(u.0)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_error)?;
    if epoch != Some(e.0) {
        return Err(StoreError::EpochChanged);
    }
    Ok(())
}
pub(crate) async fn search(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    filter: DeskSearch,
) -> Result<Vec<DeskRecord>, StoreError> {
    let limit = filter.limit.unwrap_or(25);
    if !(1..=100).contains(&limit)
        || filter.text.as_ref().is_some_and(|s| s.len() > 300)
        || filter.since.zip(filter.until).is_some_and(|(a, b)| a >= b)
    {
        return Err(StoreError::InvalidCursor);
    }
    let rows=sqlx::query("SELECT id,kind,at_ms,revision,data FROM press_records WHERE universe=$1 AND epoch=$2 AND ($3::text IS NULL OR kind=$3) AND ($4::bigint IS NULL OR at_ms>=$4) AND ($5::bigint IS NULL OR at_ms<$5) AND ($6::text IS NULL OR strpos(lower(data::text),lower($6))>0) ORDER BY at_ms DESC,id LIMIT $7")
        .bind(u.0).bind(e.0).bind(filter.kind.map(DeskKind::as_str)).bind(filter.since).bind(filter.until).bind(filter.text).bind(i64::from(limit))
        .fetch_all(&mut **tx).await.map_err(db_error)?;
    rows.into_iter()
        .map(|r| {
            Ok(DeskRecord {
                id: r.get("id"),
                kind: decode(json!(r.get::<String, _>("kind")))?,
                at: r.get("at_ms"),
                revision: r.get("revision"),
                data: r.get("data"),
            })
        })
        .collect()
}
