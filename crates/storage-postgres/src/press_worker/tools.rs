use super::*;
use orbit_application::newspaper::ArticleDraft;
use sha2::{Digest, Sha256};

pub fn permitted(purpose: &str, name: &str) -> bool {
    if matches!(
        purpose,
        "discover"
            | "research"
            | "pitch"
            | "hear"
            | "assign"
            | "investigate"
            | "contacts"
            | "write"
            | "first_read"
            | "proof"
            | "revise"
            | "mail"
    ) {
        return match name {
            "handoff" => true,
            "dispatch" => purpose == "discover",
            "review_contacts" | "select_contact" => purpose == "contacts",
            "propose_contact" => matches!(purpose, "investigate" | "mail"),
            "private_mail" => matches!(purpose, "investigate" | "write" | "mail"),
            "open_story" => purpose == "investigate",
            "commission" => purpose == "assign",
            "list_copy"
            | "return_copy"
            | "select_for_edition"
            | "manage_art"
            | "review_reader_letters"
            | "retire_guidance" => purpose == "proof",
            "file_story" => purpose == "write",
            "edit_copy" => purpose == "revise",
            "list_staff" | "read_reader_response" | "read_guidance_history" => {
                matches!(purpose, "assign" | "proof" | "discover" | "investigate")
            }
            "query_history"
            | "search_observations"
            | "read_field_guide"
            | "search_newsroom"
            | "read_record" => !matches!(purpose, "first_read" | "hear" | "contacts"),
            _ => false,
        };
    }
    let editorial = matches!(purpose, "brief" | "feedback" | "edit");
    if !editorial && !matches!(purpose, "report" | "followup") {
        return false;
    }
    match name {
        "review_reader_letters"
        | "retire_guidance"
        | "set_brief"
        | "commission"
        | "select_for_edition"
        | "edit_copy"
        | "dismiss_staff"
        | "hire_staff"
        | "manage_art"
        | "read_staff_work" => editorial,
        "read_record"
        | "read_reader_response"
        | "read_guidance_history"
        | "file_story"
        | "schedule_wake"
        | "read_field_guide"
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
        | "request_comment" => true,
        _ => false,
    }
}
pub(super) fn arguments<T: serde::de::DeserializeOwned>(
    field: &str,
    value: &Value,
) -> Result<T, StoreError> {
    serde_path_to_error::deserialize(value)
        .map_err(|e| StoreError::PressFiling(format!("{field}: {e}")))
}

pub(super) fn string<'a>(args: &'a Value, field: &str, max: usize) -> Result<&'a str, StoreError> {
    let value = args[field]
        .as_str()
        .ok_or_else(|| StoreError::PressFiling(format!("{field}: expected a string.")))?
        .trim();
    if value.is_empty() {
        return Err(StoreError::PressFiling(format!(
            "{field}: expected nonempty text."
        )));
    }
    if value.chars().count() > max {
        return Err(StoreError::PressFiling(format!(
            "{field}: exceeds {max} characters."
        )));
    }
    Ok(value)
}
pub(super) fn uuid(args: &Value, field: &str) -> Result<Uuid, StoreError> {
    Uuid::parse_str(string(args, field, 36)?)
        .map_err(|e| StoreError::PressFiling(format!("{field}: {e}")))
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
        // An older checkpoint may still contain a call to the retired interview tool.
        if (!permitted(&turn.purpose, name) && name != "await_comment")
            || call.is_empty()
            || call.len() > 256
        {
            return Err(StoreError::Conflict);
        }
        if now >= turn.deadline {
            return Err(StoreError::StaleClaim);
        }
        // Fence the RPC, newsroom mutation and replay receipt in a single transaction.
        let mut tx = self.worker_pool()?.begin().await.map_err(db_error)?;
        // Order all short desk writes with the deadline printer, including a reporter
        // filing while the editor saves the lineup. Model requests never hold this lock.
        sqlx::query("SELECT id FROM press_production WHERE id=$1 AND NOT published AND NOT missed FOR UPDATE")
            .bind(turn.production).fetch_optional(&mut *tx).await.map_err(db_error)?.ok_or(StoreError::StaleClaim)?;
        // Waiting behind another desk may have carried a live call past noon.
        // Re-read the database clock only after acquiring the publication fence.
        let now = if turn
            .history
            .pointer("/0/controlled_clock")
            .and_then(Value::as_bool)
            == Some(false)
        {
            let clock: i64 = sqlx::query_scalar(
                "SELECT floor(extract(epoch FROM clock_timestamp())*1000)::bigint",
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(db_error)?;
            if clock >= turn.deadline {
                return Err(StoreError::StaleClaim);
            }
            clock
        } else {
            now
        };
        let active:Option<Uuid>=sqlx::query_scalar("SELECT t.id FROM press_turns t JOIN press_staff s ON t.staff=s.id
          JOIN press_production p ON p.id=t.production JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch
          WHERE t.lease_token=$1 AND t.id=$2 AND t.lease_until>clock_timestamp() AND NOT t.finished
          AND NOT p.published AND NOT p.missed AND NOT p.superseded AND s.dismissed_at IS NULL
          AND t.purpose=$3 AND t.staff=$4 AND t.production=$5 AND p.generation IS NOT DISTINCT FROM $6
          AND (p.generation IS NULL OR EXISTS(SELECT FROM press_activation a WHERE (a.universe,a.epoch,a.generation)=(p.universe,p.epoch,p.generation)
              AND a.enabled AND a.paused IS NULL AND a.first_deadline<=p.deadline FOR SHARE))
          FOR UPDATE OF t FOR SHARE OF s")
            .bind(turn.token).bind(turn.id).bind(&turn.purpose).bind(turn.staff).bind(turn.production).bind(turn.generation).fetch_optional(&mut *tx).await.map_err(db_error)?;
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
        if !args.is_object() {
            return Err(StoreError::PressFiling(format!(
                "{name}: expected a JSON object of named arguments."
            )));
        }
        let result = match name {
            "propose_contact" | "review_contacts" | "select_contact" | "private_mail" => {
                crate::newspaper::contact_tool(&mut tx, turn, now, name, args).await
            }
            "dispatch" | "handoff" | "return_copy" => {
                edition::action(&mut tx, turn, name, args, now).await
            }
            "commission" if turn.generation.is_some() => {
                edition::action(&mut tx, turn, name, args, now).await
            }
            "manage_art" if turn.generation.is_some() && args.get("articles").is_none() => {
                Err(StoreError::Conflict)
            }
            "await_comment" => Err(StoreError::PressFiling(
                "Interview replies arrive automatically in the newsroom inbox.".into(),
            )),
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
            "list_staff" => staff_list(&mut tx, turn, args, now).await,
            "list_copy" => copy_list(&mut tx, turn, now.min(turn.deadline)).await,
            "commission" | "schedule_wake" => {
                commission(&mut tx, turn, name, args, command_id(turn.id, call), now).await
            }
            "hire_staff" => hire(&mut tx, turn, args, now).await,
            "manage_art" => manage_art(&mut tx, turn, args).await,
            "read_staff_work" => staff_work(&mut tx, turn, args, now).await,
            "dismiss_staff" => dismiss(&mut tx, turn, args, now).await,
            "set_brief" => brief(&mut tx, turn, args, now).await,
            "select_for_edition" => publishing::select(&mut tx, turn, args, now).await,
            "file_story" => file_copy(&mut tx, turn, args, now).await,
            "edit_copy" => edit_copy(&mut tx, turn, args, now).await,
            "query_history" | "look_up_universe" | "search_observations" => {
                self.worker_evidence(&mut tx, turn, name, args, now).await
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

async fn staff_list(
    tx: &mut Tx<'_>,
    turn: &Turn,
    args: &Value,
    at: i64,
) -> Result<Value, StoreError> {
    let before = args
        .get("before")
        .map(|_| uuid(args, "before"))
        .transpose()?;
    let mut rows:Vec<Value>=sqlx::query_scalar(
        "SELECT jsonb_build_object('id',id,'desk',desk,'byline',byline,'persona',persona,'hired_at',hired_at,
            'dismissed_at',CASE WHEN dismissed_at<=$3 THEN dismissed_at END,
            'reason',CASE WHEN dismissed_at<=$3 THEN dismissal_reason END)
         FROM press_staff WHERE universe=$1 AND epoch=$2 AND hired_at<=$3
            AND ($4::uuid IS NULL OR (hired_at,id)<(SELECT s.hired_at,s.id FROM press_staff s
                WHERE s.id=$4 AND s.universe=$1 AND s.epoch=$2 AND s.hired_at<=$3))
         ORDER BY hired_at DESC,id DESC LIMIT 41")
         .bind(turn.universe).bind(turn.epoch).bind(at).bind(before)
         .fetch_all(&mut **tx).await.map_err(db_error)?;
    let next = if rows.len() > 40 {
        rows.pop();
        rows.last().map(|s| s["id"].clone())
    } else {
        None
    };
    Ok(json!({"staff":rows,"next_before":next}))
}
async fn copy_list(tx: &mut Tx<'_>, turn: &Turn, at: i64) -> Result<Value, StoreError> {
    // Put the cited wire observations beside the copy. This lets the editor
    // spot a buried interval or a misstated milestone without a new interview.
    let rows: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id',c.id,'revision',c.revision,'article',c.copy,
                'filed_at',c.filed_at,'staff',s.id,
                'running_order',array_position(p.selection,c.id),
                'art_requested',c.id=ANY(p.art_selection),
                'standing_guidance',COALESCE((SELECT jsonb_agg(jsonb_build_object('id',g.id,'scope',g.desk,'instruction',g.instruction) ORDER BY g.desk)
                    FROM press_editorial_guidance g WHERE g.universe=$2 AND g.epoch=$3
                    AND g.desk IN ('paper',s.desk) AND g.created_at<=$4 AND (g.retired_at IS NULL OR g.retired_at>$4)),'[]'::jsonb),
                'observations', COALESCE((
                    SELECT jsonb_agg(jsonb_build_object(
                        'id',o.id, 'kind',o.kind, 'source',o.source,
                        'observed_at_utc',to_char(to_timestamp(o.observed_at/1000.0) AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI:SS'),
                        'game_at_utc',CASE WHEN jsonb_typeof(o.facts->'game_at')='number'
                            THEN to_char(to_timestamp((o.facts->>'game_at')::double precision/1000) AT TIME ZONE 'UTC','YYYY-MM-DD HH24:MI:SS') END,
                        'facts',o.facts
                    ) ORDER BY ref.ord)
                    FROM jsonb_array_elements(c.copy->'sources') WITH ORDINALITY ref(item, ord)
                    JOIN press_observations o ON o.id=(ref.item->>'id')::uuid AND o.universe=$2 AND o.epoch=$3
                    WHERE ref.item->>'kind'='Observation'
                ), '[]'::jsonb))
         FROM press_filed_copy c JOIN press_turns t ON t.id=c.author_turn_id JOIN press_staff s ON s.id=t.staff
         JOIN press_production p ON p.id=t.production WHERE t.production=$1 AND c.filed_at<=$4 ORDER BY c.filed_at,c.id",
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
    let reason = string(args, "reason", usize::MAX)?;
    let byline = string(args, "replacement_byline", usize::MAX)?;
    let persona = string(args, "replacement_persona", usize::MAX)?;
    let public_text = |key: &str| -> Result<Option<&str>, StoreError> {
        args.get(key)
            .map(|_| string(args, key, usize::MAX))
            .transpose()
            .and_then(|value| {
                if value.is_some_and(|s| !orbit_application::readable_public_text(s)) {
                    Err(StoreError::PressFiling(format!(
                        "{key} must contain readable public text."
                    )))
                } else {
                    Ok(value)
                }
            })
    };
    let bio = public_text("replacement_bio")?;
    let public_reason = public_text("public_reason")?;
    if !orbit_application::readable_public_text(byline) {
        return Err(StoreError::PressFiling(
            "replacement_byline must contain readable public text.".into(),
        ));
    }
    let (desk,former):(String,String)=sqlx::query_as("UPDATE press_staff SET dismissed_at=$4,dismissal_reason=$5 WHERE id=$1 AND universe=$2 AND epoch=$3 AND desk<>'editor' AND dismissed_at IS NULL RETURNING desk,byline")
       .bind(staff).bind(turn.universe).bind(turn.epoch).bind(now).bind(reason).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
    let replacement:Uuid=sqlx::query_scalar("INSERT INTO press_staff(universe,epoch,desk,byline,persona,hired_at,public_bio) VALUES($1,$2,$3,$4,$5,$6,$7) RETURNING id")
       .bind(turn.universe).bind(turn.epoch).bind(&desk).bind(byline).bind(persona).bind(now).bind(bio).fetch_one(&mut **tx).await.map_err(db_error)?;
    let assignment = args
        .get("assignment")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Find a fresh story on your beat. Bring the editor publishable copy.");
    enqueue(
        tx,
        turn.production,
        replacement,
        "report",
        &format!("hire:{replacement}"),
        assignment,
        now,
    )
    .await?;
    let mut body = format!("{former} has left the {desk} desk. {byline} takes over the beat.");
    if let Some(public_reason) = public_reason {
        body.push(' ');
        body.push_str(public_reason);
    }
    let mut notice = json!({"section":"Personnel","headline":"Changes at the Record","body":body});
    let notice_copy = match file_copy(tx, turn, &notice, now).await {
        Ok(filing) => filing,
        Err(StoreError::PressFiling(_) | StoreError::Conflict | StoreError::NotFound) => {
            // A name or statement can contain punctuation needing a source in
            // print. Give the editor a neutral, editable notice in that case.
            notice["body"] = json!("A new reporter has joined the paper.");
            file_copy(tx, turn, &notice, now).await?
        }
        Err(error) => return Err(error),
    };
    Ok(
        json!({"dismissed":staff,"successor":replacement,"desk":desk,"byline":byline,"public_reason":public_reason,"notice_copy":notice_copy["filed"]}),
    )
}
async fn brief(tx: &mut Tx<'_>, turn: &Turn, args: &Value, now: i64) -> Result<Value, StoreError> {
    let brief = string(args, "brief", usize::MAX)?;
    let mut assigned = 0;
    // Compatibility for a saved opening meeting from the previous worker.
    if let Some(assignments) = args.get("assignments").and_then(Value::as_object) {
        for (desk, assignment) in assignments {
            let staff:Uuid = sqlx::query_scalar("SELECT id FROM press_staff WHERE universe=$1 AND epoch=$2 AND desk=$3 AND dismissed_at IS NULL")
                .bind(turn.universe).bind(turn.epoch).bind(desk).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
            enqueue(
                tx,
                turn.production,
                staff,
                "report",
                &format!("desk:{desk}"),
                assignment.as_str().ok_or_else(|| {
                    StoreError::PressFiling(format!("assignments.{desk}: expected a string."))
                })?,
                now,
            )
            .await?;
            assigned += 1;
        }
    }
    sqlx::query("UPDATE press_production SET brief=$2 WHERE id=$1")
        .bind(turn.production)
        .bind(brief)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(json!({"assigned":assigned}))
}
async fn file_copy(
    tx: &mut Tx<'_>,
    turn: &Turn,
    args: &Value,
    now: i64,
) -> Result<Value, StoreError> {
    let mut article = args.clone();
    article["byline"] = json!(turn.byline);
    let mut draft: ArticleDraft = arguments("file_story", &article)?;
    prepare_copy(&mut draft)?;
    publishing::validate_copy(tx, turn, &mut draft, now).await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO press_filed_copy(session_id,copy,filed_at) VALUES($1,$2,$3) RETURNING id",
    )
    .bind(turn.id)
    .bind(json!(draft))
    .bind(now)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(json!({"filed":id,"revision":1}))
}

fn prepare_copy(draft: &mut ArticleDraft) -> Result<(), StoreError> {
    super::copy::prepare(draft).map_err(|error| publishing::filing_problem(error, "A reader-facing field contains a raw record ID. Put the citation in sources and remove the ID from the headline, section, body, dek and caption."))
}

async fn edit_copy(
    tx: &mut Tx<'_>,
    turn: &Turn,
    args: &Value,
    now: i64,
) -> Result<Value, StoreError> {
    let id = uuid(args, "id")?;
    let expected: i64 = arguments("revision", &args["revision"])?;
    // The production lock also fences emergency publication. Both the read
    // and the write must belong to this editor's still-open edition.
    let (current, revision): (Value, i32) = sqlx::query_as(
        "SELECT c.copy,c.revision FROM press_filed_copy c
         JOIN press_turns writer ON writer.id=c.author_turn_id
         JOIN press_production p ON p.id=writer.production
         JOIN press_turns editor ON editor.production=p.id
         JOIN press_staff s ON s.id=editor.staff
         WHERE editor.id=$1 AND ((p.generation IS NULL AND s.desk='editor') OR (editor.purpose='revise' AND editor.staff=writer.staff AND editor.parent=writer.id))
         AND c.id=$2 AND NOT p.published FOR UPDATE OF p,c",
    )
    .bind(turn.id)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?
    .ok_or(StoreError::NotFound)?;
    if i64::from(revision) != expected {
        return Err(StoreError::PressFiling(format!(
            "Draft {id} revision {expected} is stale; current revision is {revision}. Read list_copy before editing."
        )));
    }
    let mut updated = current;
    let mut changed = false;
    for field in [
        "section", "headline", "dek", "body", "image", "corrects", "sources", "quotes",
    ] {
        if let Some(value) = args.get(field) {
            updated[field] = value.clone();
            changed = true;
        }
    }
    if !changed {
        return Err(StoreError::PressFiling(
            "Supply a changed article field.".into(),
        ));
    }
    let mut draft: ArticleDraft = arguments("edit_copy", &updated)?;
    if args.get("quotes").is_none() {
        draft.quotes.retain(|quote| {
            [&draft.headline, &draft.dek, &draft.body]
                .iter()
                .any(|s| s.contains(&quote.text))
        });
    }
    prepare_copy(&mut draft)?;
    publishing::validate_copy(tx, turn, &mut draft, now).await?;
    let revision: i32 = sqlx::query_scalar(
        "UPDATE press_filed_copy SET original_copy=COALESCE(original_copy,copy),
         copy=$2,revision=revision+1 WHERE id=$1 RETURNING revision",
    )
    .bind(id)
    .bind(json!(draft))
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    sqlx::query("UPDATE press_production SET approval=NULL WHERE id=$1 AND $2=ANY(selection)")
        .bind(turn.production)
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(json!({"id": id, "revision": revision}))
}

async fn commission(
    tx: &mut Tx<'_>,
    t: &Turn,
    tool: &str,
    args: &Value,
    command: Uuid,
    now: i64,
) -> Result<Value, StoreError> {
    let target = if tool == "commission" {
        uuid(args, "staff")?
    } else {
        t.staff
    };
    let desk: String = sqlx::query_scalar("SELECT desk FROM press_staff WHERE universe=$1 AND epoch=$2 AND id=$3 AND dismissed_at IS NULL")
        .bind(t.universe).bind(t.epoch).bind(target).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
    let at = match args.get("at_ms") {
        Some(v) => arguments::<i64>("at_ms", v)?.max(now),
        None => now,
    };
    let assignment = string(args, "assignment", usize::MAX)?;
    let production = if at < t.deadline {
        t.production
    } else {
        let deadline = (at - NOON_MS)
            .div_euclid(DAY_MS)
            .checked_add(1)
            .and_then(|day| day.checked_mul(DAY_MS))
            .and_then(|day| day.checked_add(NOON_MS))
            .ok_or_else(|| {
                StoreError::PressFiling("at_ms exceeds the last supported edition deadline.".into())
            })?;
        sqlx::query_scalar(
            "INSERT INTO press_production(universe,epoch,deadline,rehearsal)
            SELECT universe,epoch,$2,rehearsal FROM press_production WHERE id=$1
            ON CONFLICT (universe,epoch,deadline) WHERE NOT superseded DO UPDATE SET deadline=excluded.deadline
            WHERE NOT press_production.published AND NOT press_production.missed RETURNING id",
        )
        .bind(t.production)
        .bind(deadline)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::StaleClaim)?
    };
    enqueue(
        tx,
        production,
        target,
        if desk == "editor" { "edit" } else { "report" },
        &format!("commission:{command}"),
        assignment,
        at,
    )
    .await?;
    Ok(json!({"staff":target,"available_at":at,"assignment":assignment}))
}

async fn hire(tx: &mut Tx<'_>, t: &Turn, args: &Value, now: i64) -> Result<Value, StoreError> {
    let desk = string(args, "desk", usize::MAX)?;
    let byline = string(args, "byline", usize::MAX)?;
    let persona = string(args, "persona", usize::MAX)?;
    let assignment = string(args, "assignment", usize::MAX)?;
    if desk == "editor"
        || desk == "paper"
        || !orbit_application::valid_social_body(desk)
        || !orbit_application::valid_social_body(byline)
    {
        return Err(StoreError::PressFiling(
            "Use a reporter desk and a readable public byline.".into(),
        ));
    }
    let staff: Uuid = sqlx::query_scalar("INSERT INTO press_staff(universe,epoch,desk,byline,persona,hired_at) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING RETURNING id")
        .bind(t.universe).bind(t.epoch).bind(desk).bind(byline).bind(persona).bind(now).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or_else(||StoreError::PressFiling("That desk already has an active reporter. Commission them or replace them.".into()))?;
    enqueue(
        tx,
        t.production,
        staff,
        "report",
        &format!("hire:{staff}"),
        assignment,
        now,
    )
    .await?;
    Ok(json!({"staff":staff,"desk":desk,"byline":byline}))
}

async fn staff_work(tx: &mut Tx<'_>, t: &Turn, args: &Value, at: i64) -> Result<Value, StoreError> {
    let staff = uuid(args, "staff")?;
    let before = args
        .get("before_deadline")
        .map(|v| arguments::<i64>("before_deadline", v))
        .transpose()?;
    let deadline: Option<i64> = sqlx::query_scalar("SELECT max(p.deadline) FROM press_production p JOIN press_turns w ON w.production=p.id WHERE p.universe=$1 AND p.epoch=$2 AND w.staff=$3 AND w.available_at<=$4 AND ($5::bigint IS NULL OR p.deadline<$5)")
        .bind(t.universe).bind(t.epoch).bind(staff).bind(at).bind(before).fetch_one(&mut **tx).await.map_err(db_error)?;
    let Some(deadline) = deadline else {
        return Ok(json!({"assignments":[],"next_before":null}));
    };
    let rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('assignment',w.assignment,'cause',w.cause,'finished',w.finished,'last_failure',w.last_failure,'filings',coalesce((SELECT jsonb_agg(jsonb_build_object('id',c.id,'article',c.copy,'original',c.original_copy,'filed_at',c.filed_at,'running_order',array_position(p.selection,c.id)) ORDER BY c.filed_at,c.id) FROM press_filed_copy c WHERE c.author_turn_id=w.id AND c.filed_at<=$5),'[]'::jsonb)) FROM press_turns w JOIN press_production p ON p.id=w.production WHERE p.universe=$1 AND p.epoch=$2 AND p.deadline=$3 AND w.staff=$4 AND w.available_at<=$5 ORDER BY w.available_at,w.id")
        .bind(t.universe).bind(t.epoch).bind(deadline).bind(staff).bind(at).fetch_all(&mut **tx).await.map_err(db_error)?;
    let published:Vec<Value>=sqlx::query_scalar(
        "SELECT jsonb_build_object('id',r.id,'headline',r.data#>>'{article,headline}',
            'up',(SELECT count(*) FROM press_article_votes v WHERE v.clipping=r.id AND v.vote='Up' AND v.at_ms<=$5),
            'down',(SELECT count(*) FROM press_article_votes v WHERE v.clipping=r.id AND v.vote='Down' AND v.at_ms<=$5),
            'corrections',(SELECT coalesce(jsonb_agg(c.id ORDER BY c.at_ms,c.id),'[]'::jsonb) FROM press_records c
                WHERE c.universe=$1 AND c.epoch=$2 AND c.kind='Clipping' AND c.data#>>'{article,corrects}'=r.id::text AND c.at_ms<=$5))
         FROM press_records r WHERE r.universe=$1 AND r.epoch=$2 AND r.kind='Clipping' AND r.at_ms=$3 AND r.credited_staff=$4 AND r.at_ms<=$5
         ORDER BY r.id")
         .bind(t.universe).bind(t.epoch).bind(deadline).bind(staff).bind(at)
         .fetch_all(&mut **tx).await.map_err(db_error)?;
    Ok(json!({"deadline":deadline,"assignments":rows,"published":published,"next_before":deadline}))
}

async fn manage_art(tx: &mut Tx<'_>, t: &Turn, args: &Value) -> Result<Value, StoreError> {
    if let Some(selection) = args.get("articles") {
        let ids: Vec<Uuid> = arguments("articles", selection)?;
        let count:i64=sqlx::query_scalar("SELECT count(*) FROM press_filed_copy c JOIN press_turns w ON w.id=c.author_turn_id WHERE c.id=ANY($1) AND w.production=$2")
            .bind(&ids).bind(t.production).fetch_one(&mut **tx).await.map_err(db_error)?;
        if count as usize != ids.len() {
            return Err(StoreError::PressFiling(
                "Choose distinct draft IDs from this edition.".into(),
            ));
        }
        sqlx::query("UPDATE press_production SET art_selection=$2 WHERE id=$1")
            .bind(t.production)
            .bind(&ids)
            .execute(&mut **tx)
            .await
            .map_err(db_error)?;
        return Ok(json!({"articles":ids}));
    }
    let clip = uuid(args, "clipping")?;
    if args["resume"] == true {
        // An editor can commission a photo on a previously unillustrated clipping.
        // Verify membership in the printed issue, rather than trusting a raw record ID.
        sqlx::query("INSERT INTO press_illustrations(inside_edition,clipping)
            SELECT e.id,r.id FROM press_records r JOIN press_editions e
              ON e.id=(r.data#>>'{article,edition}')::uuid AND e.universe=r.universe AND e.epoch=r.epoch
            WHERE r.id=$1 AND r.universe=$2 AND r.epoch=$3 AND r.kind='Clipping'
              AND EXISTS (SELECT 1 FROM jsonb_array_elements(e.edition->'articles') a WHERE a->>'id'=r.id::text)
            ON CONFLICT(clipping) DO NOTHING")
            .bind(clip).bind(t.universe).bind(t.epoch).execute(&mut **tx).await.map_err(db_error)?;
    }
    let metadata:Option<Value>=sqlx::query_scalar(
        "SELECT jsonb_build_object('edition',j.publication,'clipping',j.clipping,'finished',j.asset_key IS NOT NULL,
            'alt',j.alt,'caption',j.caption,'attempts',j.attempts,'last_failure',j.last_failure)
         FROM press_illustrations j JOIN press_editions e ON e.id=j.publication
         WHERE j.clipping=$1 AND e.universe=$2 AND e.epoch=$3 FOR UPDATE OF j")
        .bind(clip).bind(t.universe).bind(t.epoch).fetch_optional(&mut **tx).await.map_err(db_error)?;
    let previous = metadata.ok_or(StoreError::NotFound)?;
    if args.get("caption").is_some() || args.get("alt").is_some() {
        if previous["finished"] != true {
            return Err(StoreError::PressFiling(
                "Caption edits require a finished illustration.".into(),
            ));
        }
        let caption = args
            .get("caption")
            .map(|_| string(args, "caption", usize::MAX))
            .transpose()?;
        let alt = args
            .get("alt")
            .map(|_| string(args, "alt", usize::MAX))
            .transpose()?;
        if [caption, alt]
            .into_iter()
            .flatten()
            .any(|s| !orbit_application::readable_public_text(s))
        {
            return Err(StoreError::PressFiling(
                "Supply readable public caption and alt text.".into(),
            ));
        }
        sqlx::query("UPDATE press_illustrations SET caption=coalesce($2,caption),alt=coalesce($3,alt) WHERE clipping=$1")
            .bind(clip).bind(caption).bind(alt).execute(&mut **tx).await.map_err(db_error)?;
    } else if args["resume"] == true && previous["finished"] != true {
        sqlx::query("UPDATE press_illustrations SET available_at=now(),attempts=0,last_failure=NULL,lease_token=NULL WHERE clipping=$1 AND (lease_token IS NULL OR available_at<=now())")
            .bind(clip).execute(&mut **tx).await.map_err(db_error)?;
    }
    Ok(json!({"art":previous,"applied":args}))
}
