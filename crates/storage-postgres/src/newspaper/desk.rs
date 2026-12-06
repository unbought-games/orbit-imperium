use super::*;

pub(super) async fn references(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    at: i64,
    sources: &[SourceRef],
) -> Result<Vec<(String, Uuid)>, StoreError> {
    // Only the publisher uses the private sender to deliver a notice. Notes and
    // worker-tool receipts never receive these identities.
    let mut publishable_letters = Vec::new();
    for source in sources {
        if source.kind == "Observation" {
            let found:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM press_observations WHERE universe=$1 AND epoch=$2 AND id=$3 AND observed_at<=$4 AND recorded_at<=$4)")
                .bind(u.0).bind(e.0).bind(source.id).bind(at).fetch_one(&mut **tx).await.map_err(db_error)?;
            if !found {
                return Err(StoreError::NotFound);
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
            .ok_or(StoreError::NotFound)?;
            publishable_letters.push(letter);
        } else {
            let kind: DeskKind =
                serde_json::from_value(json!(source.kind)).map_err(|_| StoreError::Conflict)?;
            if record(tx, u, e, kind, source.id).await?.at > at {
                return Err(StoreError::NotFound);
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
) -> Result<DeskRecord, StoreError> {
    let note = record(tx, u, e, DeskKind::Note, id).await?;
    if note.data["staff"] != json!(staff) {
        return Err(StoreError::NotFound);
    }
    if note.revision != rev {
        return Err(StoreError::Conflict);
    }
    Ok(note)
}
pub(crate) async fn mutate(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    staff: Uuid,
    command_id: Uuid,
    at: i64,
    action: DeskAction,
) -> Result<Uuid, StoreError> {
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
                return Err(StoreError::Conflict);
            }
            if !orbit_application::readable_public_text(&handoff) {
                return Err(StoreError::Conflict);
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
                return Err(StoreError::Conflict);
            }
            if !orbit_application::readable_public_text(&handoff) {
                return Err(StoreError::Conflict);
            }
            references(tx, u, e, at, &sources).await?;
            let r = record(tx, u, e, DeskKind::Story, story).await?;
            revise(tx,&r,revision,at,json!({"staff":staff,"byline":byline,"title":title,"handoff":handoff,"closed":closed,"sources":sources})).await?;
            story
        }
        DeskAction::WriteNote {
            story,
            body,
            sources,
        } => {
            if !orbit_application::readable_public_text(&body) {
                return Err(StoreError::Conflict);
            }
            if let Some(id) = story {
                record(tx, u, e, DeskKind::Story, id).await?;
            }
            references(tx, u, e, at, &sources).await?;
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
                return Err(StoreError::Conflict);
            }
            references(tx, u, e, at, &sources).await?;
            let r = owned_note(tx, u, e, staff, note, revision).await?;
            revise(tx,&r,revision,at,json!({"staff":staff,"byline":byline,"story":r.data["story"],"body":body,"sources":sources})).await?;
            note
        }
        DeskAction::DeleteNote { note, revision } => {
            owned_note(tx, u, e, staff, note, revision).await?;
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
            if !orbit_application::readable_public_text(&question) {
                return Err(StoreError::Conflict);
            }
            if requested != byline || deadline <= at {
                return Err(StoreError::Conflict);
            }
            record(tx, u, e, DeskKind::Story, story).await?;
            let name = player_name(tx, u, player).await?;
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
        let id = mutate(&mut tx, u, e, staff, command_id, at, action).await?;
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
