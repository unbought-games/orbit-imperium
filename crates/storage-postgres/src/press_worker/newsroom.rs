use super::tools::{arguments, uuid};
use super::*;
use orbit_application::newspaper::{DeskAction, DeskKind, DeskSearch, NEWSPAPER_ART, SourceRef};

impl PgStore {
    pub(super) async fn worker_desk(
        &self,
        tx: &mut Tx<'_>,
        t: &Turn,
        command: Uuid,
        name: &str,
        args: &Value,
        now: i64,
    ) -> Result<Value, StoreError> {
        let u = UniverseId(t.universe);
        let e = Epoch(t.epoch);
        if name == "search_newsroom" {
            let mut filters = args.clone();
            if let Some(fields) = filters.as_object_mut() {
                fields.remove("before");
            }
            let q: DeskSearch = arguments(name, &filters)?;
            let limit = i64::from(q.limit.unwrap_or(20).clamp(1, 100));
            let before = args
                .get("before")
                .filter(|v| !v.is_null())
                .map(|_| uuid(args, "before"))
                .transpose()?;
            let mut records:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',r.id,'kind',r.kind,'at',r.at_ms,'revision',r.revision,'data',r.data)
                FROM press_records r WHERE r.universe=$1 AND r.epoch=$2 AND ($3::text IS NULL OR r.kind=$3)
                AND (NOT $9 OR r.kind IN ('Tip','Dispute','Reply','Ad','Clipping'))
                AND ($4::text IS NULL OR strpos(lower(r.data::text),lower($4))>0)
                AND ($5::bigint IS NULL OR r.at_ms>=$5) AND r.at_ms<$6
                AND ($7::uuid IS NULL OR (r.at_ms,r.id)<(SELECT c.at_ms,c.id FROM press_records c
                    WHERE c.universe=$1 AND c.epoch=$2 AND c.id=$7))
                ORDER BY r.at_ms DESC,r.id DESC LIMIT $8")
                .bind(t.universe).bind(t.epoch).bind(q.kind.map(|k|k.as_str())).bind(q.text).bind(q.since)
                .bind(q.until.unwrap_or(i64::MAX).min(now.min(t.deadline).saturating_add(1)))
                .bind(before).bind(limit+1).bind(t.generation.is_some()).fetch_all(&mut **tx).await.map_err(db_error)?;
            let more = records.len() > limit as usize;
            records.truncate(limit as usize);
            let next = if more {
                records.last().map(|r| &r["id"])
            } else {
                None
            };
            return Ok(json!({"results":records,"next_before":next}));
        }
        if name == "read_record" {
            let kind: DeskKind = arguments("kind", &args["kind"])?;
            if t.generation.is_some()
                && matches!(kind, DeskKind::Story | DeskKind::Note | DeskKind::Interview)
            {
                return Err(StoreError::NotFound);
            }
            let record = self.press_record(u, e, kind, uuid(args, "id")?).await?;
            if record.at > now.min(t.deadline) {
                return Err(StoreError::NotFound);
            }
            return Ok(json!(record));
        }
        let action_name = match name {
            "open_story" => "OpenStory",
            "revise_story" => "ReviseStory",
            "create_note" => "WriteNote",
            "update_note" => "EditNote",
            "delete_note" => "DeleteNote",
            "request_comment" => "Ask",
            _ => return Err(StoreError::Conflict),
        };
        let mut action = args.clone();
        action["type"] = json!(action_name);
        if name == "request_comment" {
            action["byline"] = json!(t.byline);
            action["deadline"] = json!(t.deadline);
        }
        let action: DeskAction = arguments(name, &action).or_else(|error| {
            // Serde's internally tagged DeskAction buffers the variant fields and loses
            // their path. Diagnose malformed source lists against the same SourceRef type.
            if let Some(sources) = action.get("sources") {
                serde_path_to_error::deserialize::<_, Vec<SourceRef>>(sources).map_err(|e| {
                    StoreError::PressFiling(format!("{name}.sources{}: {}", e.path(), e.inner()))
                })?;
            }
            Err(error)
        })?;
        let id = crate::newspaper::press_desk_mutate(
            tx,
            (u, e),
            t.staff,
            command,
            now.min(t.deadline),
            action,
            super::publishing::filing_problem,
        )
        .await?;
        if name == "request_comment" {
            return Ok(
                json!({"interview":id,"message":"The reply will appear in the newsroom inbox when it arrives. You can continue reporting."}),
            );
        }
        Ok(json!(id))
    }

    /// A bounded digest starts a fresh context. Only the public newsroom record
    /// projection is included; source-account mappings stay outside this boundary.
    pub async fn press_handoff(&self, t: &Turn, known_at: i64) -> Result<Value, StoreError> {
        if t.generation.is_some() {
            let mut tx = self.pool.begin().await.map_err(db_error)?;
            let result = edition::packet(&mut tx, t, known_at).await?;
            tx.commit().await.map_err(db_error)?;
            return Ok(result);
        }
        // Include structured source material. Additional pages and any cited
        // record can be retrieved by ID, without truncating its evidence.
        let records:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'kind',kind,'at',at_ms,'revision',revision,'data',data)
            FROM press_records WHERE universe=$1 AND epoch=$2 AND at_ms<=$3 ORDER BY at_ms DESC,id DESC LIMIT 20")
            .bind(t.universe).bind(t.epoch).bind(known_at).fetch_all(&self.pool).await.map_err(db_error)?;
        let lineup:Value=sqlx::query_scalar("SELECT jsonb_build_object('articles',coalesce(selection,'{}'::uuid[]),'masthead',masthead,'figures',figures)
            FROM press_production WHERE id=$1").bind(t.production).fetch_one(&self.pool).await.map_err(db_error)?;
        let desks:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('staff',s.id,'byline',s.byline,'desk',s.desk,'filings',
                (SELECT count(*) FROM press_filed_copy c JOIN press_turns w ON w.id=c.author_turn_id WHERE w.production=$1 AND w.staff=s.id AND c.filed_at<=$4))
            FROM press_staff s WHERE s.universe=$2 AND s.epoch=$3 AND s.dismissed_at IS NULL ORDER BY s.desk")
            .bind(t.production).bind(t.universe).bind(t.epoch).bind(known_at).fetch_all(&self.pool).await.map_err(db_error)?;
        let name: Option<String> = sqlx::query_scalar("SELECT name FROM universes WHERE id=$1")
            .bind(t.universe)
            .fetch_one(&self.pool)
            .await
            .map_err(db_error)?;
        let prior:Option<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'number',number,'headline',edition->>'headline','published_at',closes_at,
                'figures',edition->'figures','headlines',jsonb_path_query_array(edition,'$.articles[*].headline'))
            FROM press_editions WHERE universe=$1 AND epoch=$2 AND closes_at<$3 AND closes_at<=$4 ORDER BY closes_at DESC LIMIT 1")
            .bind(t.universe).bind(t.epoch).bind(t.deadline).bind(known_at).fetch_optional(&self.pool).await.map_err(db_error)?;
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let reader_response = feedback::handoff(&mut tx, t, known_at).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(
            json!({"reader_response":reader_response,"universe":name,"deadline_utc_ms":t.deadline,"deadline_utc":super::evidence::utc_time(t.deadline),"assignment":t.assignment,
                  "brief":t.brief,"running_edition":lineup,"desks":desks,"previous_front_page":prior,"recent_newsroom_records":records,"cleared_illustrations":NEWSPAPER_ART}),
        )
    }
}

pub(super) async fn wake_reporters(
    tx: &mut Tx<'_>,
    production: Uuid,
    u: UniverseId,
    e: Epoch,
    now: i64,
    deadline: i64,
) -> Result<(), StoreError> {
    // A wake opens the live inbox; it isn't an assignment per event. A batch
    // of standings, a set of tips, or several new drafts need only one read.
    sqlx::query(include_str!("wake.sql"))
        .bind(production)
        .bind(u.0)
        .bind(e.0)
        .bind(now)
        .bind(deadline - DAY_MS)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(())
}
