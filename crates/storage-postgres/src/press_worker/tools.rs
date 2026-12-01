use super::*;
use orbit_application::newspaper::ArticleDraft;
use sha2::{Digest, Sha256};

pub fn permitted(purpose: &str, name: &str) -> bool {
    match name {
        "review_reader_letters" => purpose == "feedback",
        "retire_guidance" => matches!(purpose, "feedback" | "brief"),
        "read_record" | "read_reader_response" | "read_guidance_history" => matches!(
            purpose,
            "brief" | "feedback" | "report" | "followup" | "edit"
        ),
        "set_brief" => purpose == "brief",
        "file_story" | "await_comment" => matches!(purpose, "report" | "followup"),
        "select_for_edition" | "edit_copy" => purpose == "edit",
        "dismiss_staff" => matches!(purpose, "brief" | "edit"),
        "read_field_guide"
        | "look_up_universe"
        | "search_observations"
        | "search_newsroom"
        | "list_staff"
        | "list_copy"
        | "open_story"
        | "revise_story"
        | "create_note"
        | "update_note"
        | "delete_note"
        | "request_comment" => matches!(purpose, "brief" | "report" | "followup" | "edit"),
        _ => false,
    }
}
pub(super) fn string<'a>(args: &'a Value, field: &str, max: usize) -> Result<&'a str, StoreError> {
    args.get(field)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().count() <= max)
        .ok_or(StoreError::Conflict)
}
pub(super) fn uuid(args: &Value, field: &str) -> Result<Uuid, StoreError> {
    Uuid::parse_str(string(args, field, 36)?).map_err(|_| StoreError::Conflict)
}
fn command_id(turn: Uuid, call: &str) -> Uuid {
    let mut hash = Sha256::new();
    hash.update(turn.as_bytes());
    hash.update(call.as_bytes());
    let digest = hash.finalize();
    Uuid::from_slice(&digest[..16]).expect("16 byte digest prefix")
}
impl PgStore {
    pub async fn press_worker_tool(
        &self,
        turn: &Turn,
        call: &str,
        name: &str,
        args: &Value,
        now: i64,
    ) -> Result<Value, StoreError> {
        if !permitted(&turn.purpose, name) || call.is_empty() || call.len() > 256 {
            return Err(StoreError::Conflict);
        }
        // Fence the RPC, newsroom mutation and replay receipt in a single transaction.
        let mut tx = self.worker_pool()?.begin().await.map_err(db_error)?;
        let active:Option<Uuid>=sqlx::query_scalar("SELECT t.id FROM press_turns t JOIN press_staff s ON t.staff=s.id
          JOIN press_production p ON p.id=t.production JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch
          WHERE t.lease_token=$1 AND t.id=$2 AND t.lease_until>clock_timestamp() AND NOT t.finished
          AND NOT p.published AND s.dismissed_at IS NULL FOR UPDATE OF t FOR SHARE OF s")
            .bind(turn.token).bind(turn.id).fetch_optional(&mut *tx).await.map_err(db_error)?;
        if active.is_none() {
            return Err(StoreError::StaleClaim);
        }
        if let Some((old_name, old_args, result)) = sqlx::query_as::<_, (String, Value, Value)>(
            "SELECT tool,arguments,result FROM press_tool_receipts WHERE turn_id=$1 AND call_id=$2",
        )
        .bind(turn.id)
        .bind(call)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?
        {
            return if name == old_name && *args == old_args {
                Ok(result)
            } else {
                Err(StoreError::Conflict)
            };
        }
        let result = match name {
            "review_reader_letters" => {
                feedback::review(&mut tx, turn, args, now.min(turn.deadline)).await
            }
            "retire_guidance" => {
                feedback::retire_tool(&mut tx, turn, args, now.min(turn.deadline)).await
            }
            "read_reader_response" => {
                feedback::read_response(&mut tx, turn, args, now.min(turn.deadline)).await
            }
            "read_guidance_history" => {
                feedback::history(&mut tx, turn, args, now.min(turn.deadline)).await
            }
            "read_field_guide" => field_guide::read(&mut tx, turn, args).await,
            "list_staff" => staff_list(&mut tx, turn).await,
            "list_copy" => copy_list(&mut tx, turn, now.min(turn.deadline)).await,
            "dismiss_staff" => dismiss(&mut tx, turn, args, now).await,
            "set_brief" => brief(&mut tx, turn, args, now).await,
            "select_for_edition" => publishing::select(&mut tx, turn, args, now).await,
            "file_story" => file_copy(&mut tx, turn, args).await,
            "edit_copy" => edit_copy(&mut tx, turn, args).await,
            "await_comment" => newsroom::await_comment(&mut tx, turn, args).await,
            "look_up_universe" | "search_observations" => {
                self.worker_evidence(turn, name, args, now).await
            }
            _ => {
                self.worker_desk(&mut tx, turn, command_id(turn.id, call), name, args, now)
                    .await
            }
        }?;
        sqlx::query("INSERT INTO press_tool_receipts(turn_id,call_id,tool,arguments,result) VALUES ($1,$2,$3,$4,$5)")
            .bind(turn.id).bind(call).bind(name).bind(args).bind(&result).execute(&mut *tx).await.map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        Ok(result)
    }
}

async fn staff_list(tx: &mut Tx<'_>, turn: &Turn) -> Result<Value, StoreError> {
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',id,'desk',desk,'byline',byline,'persona',persona,'hired_at',hired_at,'dismissed_at',dismissed_at,'reason',dismissal_reason)
         FROM press_staff WHERE universe=$1 AND epoch=$2 ORDER BY hired_at DESC,desk LIMIT 40")
         .bind(turn.universe).bind(turn.epoch).fetch_all(&mut **tx).await.map_err(db_error)?;
    Ok(json!(rows))
}
async fn copy_list(tx: &mut Tx<'_>, turn: &Turn, at: i64) -> Result<Value, StoreError> {
    // Put the cited wire observations beside the copy. This lets the editor
    // spot a buried interval or a misstated milestone without a new interview.
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id',c.id,'revision',c.revision,'article',c.copy,
                'standing_guidance',COALESCE((SELECT jsonb_agg(jsonb_build_object('id',g.id,'scope',g.desk,'instruction',g.instruction) ORDER BY g.desk)
                    FROM press_editorial_guidance g WHERE g.universe=$2 AND g.epoch=$3
                    AND g.desk IN ('paper',s.desk) AND g.created_at<=$4 AND (g.retired_at IS NULL OR g.retired_at>$4)),'[]'::jsonb),
                'observations', COALESCE((
                    SELECT jsonb_agg(jsonb_build_object(
                        'id',o.id, 'kind',o.kind, 'source',o.source,
                        'observed_at_utc',to_char(to_timestamp(o.observed_at/1000.0) AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI:SS'),
                        'game_at_utc',CASE WHEN jsonb_typeof(o.facts->'game_at')='number'
                            THEN to_char(to_timestamp((o.facts->>'game_at')::double precision/1000) AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI:SS') END,
                        'facts',CASE WHEN octet_length(o.facts::text)<=2048 THEN o.facts END
                    ) ORDER BY ref.ord)
                    FROM jsonb_array_elements(c.copy->'sources') WITH ORDINALITY ref(item, ord)
                    JOIN press_observations o ON o.id=(ref.item->>'id')::uuid AND o.universe=$2 AND o.epoch=$3
                    WHERE ref.item->>'kind'='Observation'
                ), '[]'::jsonb))
         FROM press_filed_copy c JOIN press_turns t ON t.id=c.turn_id JOIN press_staff s ON s.id=t.staff
         WHERE t.production=$1 ORDER BY t.available_at,t.cause",
    )
    .bind(turn.production)
    .bind(turn.universe)
    .bind(turn.epoch)
    .bind(at)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(json!(rows))
}
async fn dismiss(
    tx: &mut Tx<'_>,
    turn: &Turn,
    args: &Value,
    now: i64,
) -> Result<Value, StoreError> {
    let staff = uuid(args, "staff")?;
    let reason = string(args, "reason", 800)?;
    let byline = string(args, "replacement_byline", 70)?;
    let persona = string(args, "replacement_persona", 600)?;
    // Pending tool calls from earlier releases may lack publication copy.
    let public_text = |key: &str, max| -> Result<Option<&str>, StoreError> {
        if args.get(key).is_none() {
            return Ok(None);
        }
        let value = string(args, key, max)?;
        if !orbit_application::valid_social_body(value)
            || value.contains(['"', '“', '”', '\n', '\r'])
        {
            return Err(StoreError::Conflict);
        }
        Ok(Some(value))
    };
    let bio = public_text("replacement_bio", 360)?;
    let public_reason = public_text("public_reason", 160)?;
    if !orbit_application::valid_social_body(byline) || byline.contains(['"', '“', '”', '\n', '\r'])
    {
        return Err(StoreError::Conflict);
    }
    let desk:String=sqlx::query_scalar("UPDATE press_staff SET dismissed_at=$4,dismissal_reason=$5 WHERE id=$1 AND universe=$2 AND epoch=$3 AND desk<>'editor' AND dismissed_at IS NULL RETURNING desk")
       .bind(staff).bind(turn.universe).bind(turn.epoch).bind(now).bind(reason).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
    let replacement:Uuid=sqlx::query_scalar("INSERT INTO press_staff(universe,epoch,desk,byline,persona,hired_at,public_bio) VALUES($1,$2,$3,$4,$5,$6,$7) RETURNING id")
       .bind(turn.universe).bind(turn.epoch).bind(&desk).bind(byline).bind(persona).bind(now).bind(bio).fetch_one(&mut **tx).await.map_err(db_error)?;
    // The fired writer's transcript and filed copy retain their original bylines.
    sqlx::query("INSERT INTO press_turns(production,staff,purpose,cause,assignment,available_at)
       SELECT production,$2,purpose,cause || ':' || $2::uuid::text,assignment,available_at FROM press_turns
       WHERE staff=$1 AND NOT finished AND production=$3 ON CONFLICT DO NOTHING")
       .bind(staff).bind(replacement).bind(turn.production).execute(&mut **tx).await.map_err(db_error)?;
    Ok(
        json!({"dismissed":staff,"successor":replacement,"desk":desk,"byline":byline,"public_reason":public_reason}),
    )
}
async fn brief(tx: &mut Tx<'_>, turn: &Turn, args: &Value, now: i64) -> Result<Value, StoreError> {
    let brief = string(args, "brief", 2400)?;
    let assignments = args.get("assignments").ok_or(StoreError::Conflict)?;
    for desk in ["salvage", "community", "diplomacy"] {
        let assignment = string(assignments, desk, 1200)?;
        let staff:Uuid=sqlx::query_scalar("SELECT id FROM press_staff WHERE universe=$1 AND epoch=$2 AND desk=$3 AND dismissed_at IS NULL")
           .bind(turn.universe).bind(turn.epoch).bind(desk).fetch_one(&mut **tx).await.map_err(db_error)?;
        enqueue(
            tx,
            turn.production,
            staff,
            "report",
            &format!("desk:{desk}"),
            assignment,
            now,
        )
        .await?;
    }
    sqlx::query("UPDATE press_production SET brief=$2 WHERE id=$1")
        .bind(turn.production)
        .bind(brief)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(json!({"completed":true,"assigned":3}))
}
async fn file_copy(tx: &mut Tx<'_>, turn: &Turn, args: &Value) -> Result<Value, StoreError> {
    let mut article = args.clone();
    article["byline"] = json!(turn.byline);
    let mut draft: ArticleDraft = serde_json::from_value(article).map_err(|error| {
        StoreError::PressFiling(format!("Correct the file_story arguments: {error}"))
    })?;
    prepare_copy(&mut draft)?;
    publishing::validate_copy(tx, turn, &mut draft).await?;
    let id:Uuid=sqlx::query_scalar("INSERT INTO press_filed_copy(turn_id,copy) VALUES($1,$2) ON CONFLICT(turn_id) DO UPDATE SET copy=excluded.copy RETURNING id")
      .bind(turn.id).bind(json!(draft)).fetch_one(&mut **tx).await.map_err(db_error)?;
    Ok(json!({"completed":true,"filed":id}))
}

fn prepare_copy(draft: &mut ArticleDraft) -> Result<(), StoreError> {
    super::copy::prepare(draft).map_err(|error| publishing::filing_problem(error, "A reader-facing field contains a raw record ID. Put the citation in sources and remove the ID from the headline, section, body, dek and caption."))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CopyEdit {
    id: Uuid,
    revision: i32,
    headline: Option<String>,
    dek: Option<String>,
    body: Option<String>,
}

async fn edit_copy(tx: &mut Tx<'_>, turn: &Turn, args: &Value) -> Result<Value, StoreError> {
    let edit: CopyEdit = serde_json::from_value(args.clone())
        .map_err(|e| StoreError::PressFiling(format!("Correct the edit_copy arguments: {e}")))?;
    if edit.headline.is_none() && edit.dek.is_none() && edit.body.is_none() {
        return Err(StoreError::PressFiling(
            "Supply a replacement headline, dek or body.".into(),
        ));
    }
    // The production lock also fences emergency publication. Both the read
    // and the write must belong to this editor's still-open edition.
    let (current, revision): (Value, i32) = sqlx::query_as(
        "SELECT c.copy,c.revision FROM press_filed_copy c
         JOIN press_turns writer ON writer.id=c.turn_id
         JOIN press_production p ON p.id=writer.production
         JOIN press_turns editor ON editor.production=p.id
         JOIN press_staff s ON s.id=editor.staff
         WHERE editor.id=$1 AND editor.purpose='edit' AND s.desk='editor'
         AND c.id=$2 AND p.selection IS NULL AND NOT p.published FOR UPDATE OF p,c",
    )
    .bind(turn.id)
    .bind(edit.id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?
    .ok_or(StoreError::NotFound)?;
    if revision != edit.revision {
        return Err(StoreError::PressFiling(
            "This copy has changed. Read list_copy and edit its current revision.".into(),
        ));
    }
    let mut draft: ArticleDraft =
        serde_json::from_value(current).map_err(|_| StoreError::CorruptData)?;
    if let Some(headline) = edit.headline {
        draft.headline = headline;
    }
    if let Some(dek) = edit.dek {
        draft.dek = dek;
    }
    if let Some(body) = edit.body {
        draft.body = body;
    }
    draft.quotes.retain(|quote| {
        [&draft.headline, &draft.dek, &draft.body]
            .iter()
            .any(|field| field.contains(&quote.text))
    });
    let source_count = draft.sources.len();
    prepare_copy(&mut draft)?;
    if draft.sources.len() != source_count {
        return Err(StoreError::PressFiling(
            "An edit must use the filing's existing sources.".into(),
        ));
    }
    publishing::validate_copy(tx, turn, &mut draft).await?;
    let revision: i32 = sqlx::query_scalar(
        "UPDATE press_filed_copy SET original_copy=COALESCE(original_copy,copy),
         copy=$2,revision=revision+1 WHERE id=$1 RETURNING revision",
    )
    .bind(edit.id)
    .bind(json!(draft))
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(json!({"id": edit.id, "revision": revision}))
}

impl PgStore {
    /// After two rejected mandatory filings, release the other desks. The
    /// transcript retains the real attempts. No model byline is manufactured.
    pub async fn press_finish_unfiled(
        &self,
        t: &Turn,
        history: &Value,
        now: i64,
    ) -> Result<(), StoreError> {
        let mut tx = self.worker_pool()?.begin().await.map_err(db_error)?;
        let authorized:Option<Uuid>=sqlx::query_scalar("SELECT t.id FROM press_turns t JOIN press_production p ON p.id=t.production
            JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch JOIN press_staff s ON s.id=t.staff
            WHERE t.id=$1 AND t.lease_token=$2 AND t.lease_until>clock_timestamp() AND NOT t.finished AND NOT p.published AND s.dismissed_at IS NULL
            FOR UPDATE OF t,p FOR SHARE OF s")
            .bind(t.id).bind(t.token).fetch_optional(&mut *tx).await.map_err(db_error)?;
        if authorized.is_none() {
            return Err(StoreError::StaleClaim);
        }
        let disposition = match t.purpose.as_str() {
            "feedback" => "Reader mail left pending for the next intake",
            "brief" => {
                brief(&mut tx,t,&json!({"brief":"Work the standing desks. Follow up on existing story files, the latest evidence, and reader tips.",
                    "assignments":{"salvage":"Check the public debris observations and follow the salvage leads.",
                    "community":"Check the tip desk, interviews and classifieds for a player story.",
                    "diplomacy":"Review disputes, alliance developments and previously published claims."}}),now).await?;
                "Standing desk assignments issued"
            }
            "edit" => {
                let retained = publishing::retained_layout(&mut tx, t.production)
                    .await?
                    .unwrap_or_default();
                let retained = feedback::cleared_fallback(
                    &mut tx,
                    t.production,
                    Some(&retained),
                    now.min(t.deadline),
                )
                .await?;
                sqlx::query("UPDATE press_production SET selection=$2 WHERE id=$1")
                    .bind(t.production)
                    .bind(retained)
                    .execute(&mut *tx)
                    .await
                    .map_err(db_error)?;
                "Closed layout using only previously accepted copy"
            }
            "report" | "followup" => "Closed without filed copy",
            _ => return Err(StoreError::Conflict),
        };
        let mut transcript = history.clone();
        transcript
            .as_array_mut()
            .ok_or(StoreError::CorruptData)?
            .push(json!({"scheduler":disposition}));
        sqlx::query("UPDATE press_turns SET history=$2,pending=NULL,finished=true,lease_token=NULL,lease_until=NULL,last_failure='press_filing_fallback' WHERE id=$1")
            .bind(t.id).bind(transcript).execute(&mut *tx).await.map_err(db_error)?;
        tx.commit().await.map_err(db_error)
    }
}
