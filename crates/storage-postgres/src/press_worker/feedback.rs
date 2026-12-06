//! The durable decision, not delivery to an LLM context, acknowledges a letter.
use super::*;
use serde::Deserialize;
use std::collections::BTreeSet;

async fn lessons(tx: &mut Tx<'_>, t: &Turn, desk: &str, at: i64) -> Result<Vec<Value>, StoreError> {
    sqlx::query_scalar(
        "SELECT jsonb_build_object('id',id,'scope',desk,'instruction',instruction,'source_letter',letter)
         FROM press_editorial_guidance WHERE universe=$1 AND epoch=$2 AND created_at<=$4
         AND (retired_at IS NULL OR retired_at>$4) AND (desk='paper' OR $3='editor' OR desk=$3)
         ORDER BY desk,id")
    .bind(t.universe).bind(t.epoch).bind(desk).bind(at).fetch_all(&mut **tx).await.map_err(db_error)
}

async fn votes(
    tx: &mut Tx<'_>,
    t: &Turn,
    at: i64,
    before: Option<Uuid>,
) -> Result<Value, StoreError> {
    let mut rows:Vec<Value>=sqlx::query_scalar(
        "WITH rated AS (SELECT clipping,max(at_ms) last_vote,
                count(*) FILTER(WHERE vote='Up') up, count(*) FILTER(WHERE vote='Down') down
            FROM press_article_votes WHERE universe=$1 AND epoch=$2 AND at_ms<=$3 GROUP BY clipping)
         SELECT jsonb_build_object('clipping',r.id,'headline',r.data#>>'{article,headline}', 'byline',r.data#>>'{article,byline}',
            'up',rated.up,'down',rated.down) FROM rated JOIN press_records r ON r.id=rated.clipping
         WHERE $4::uuid IS NULL OR (rated.last_vote,r.id)<(SELECT c.last_vote,c.clipping FROM rated c WHERE c.clipping=$4)
         ORDER BY rated.last_vote DESC,r.id DESC LIMIT 13")
        .bind(t.universe).bind(t.epoch).bind(at).bind(before).fetch_all(&mut **tx).await.map_err(db_error)?;
    let next = if rows.len() > 12 {
        rows.pop();
        rows.last().map(|r| r["clipping"].clone())
    } else {
        None
    };
    Ok(json!({"votes":rows,"next_before":next}))
}

pub(super) async fn handoff(tx: &mut Tx<'_>, t: &Turn, at: i64) -> Result<Value, StoreError> {
    let mut result = json!({"standing_guidance":lessons(tx,t,&t.desk,at).await?});
    if t.desk == "editor" {
        let page = votes(tx, t, at, None).await?;
        result["article_votes"] = page["votes"].clone();
        result["votes_before"] = page["next_before"].clone();
    }
    Ok(result)
}

pub(super) async fn read_response(
    tx: &mut Tx<'_>,
    t: &Turn,
    args: &Value,
    at: i64,
) -> Result<Value, StoreError> {
    if args["votes"] == true {
        let before = args
            .get("before")
            .map(|_| tools::uuid(args, "before"))
            .transpose()?;
        return votes(tx, t, at, before).await;
    }
    if args.get("letter").is_some() {
        let letter = tools::uuid(args, "letter")?;
        if args.get("before").is_some() || args.get("clipping").is_some() {
            return Err(detail(
                "Look up a letter by ID alone or page through a clipping's responses.",
            ));
        }
        let editor = t.desk == "editor";
        return sqlx::query_scalar(
            "SELECT jsonb_build_object('id',l.id,'clipping',l.clipping,'headline',c.data#>>'{article,headline}',
                'body',l.body,'passage',l.passage,'signed_by',l.author_name,'may_print',l.may_print,
                'decision',CASE WHEN $5 AND d.letter IS NOT NULL THEN jsonb_build_object('disposition',d.disposition,
                    'reason',d.reason,'lesson',d.lesson,'dispute',d.dispute) END)
             FROM press_reader_letters l JOIN press_records c ON c.id=l.clipping
             LEFT JOIN press_feedback_decisions d ON d.letter=l.id AND d.at_ms<=$4
             WHERE l.id=$1 AND l.universe=$2 AND l.epoch=$3 AND l.at_ms<=$4 AND ($5 OR l.may_print)")
            .bind(letter).bind(t.universe).bind(t.epoch).bind(at).bind(editor)
            .fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound);
    }
    let clip: Option<Uuid> = args
        .get("clipping")
        .map(|_| tools::uuid(args, "clipping"))
        .transpose()?;
    let cursor: Option<Uuid> = args
        .get("before")
        .map(|_| tools::uuid(args, "before"))
        .transpose()?;
    let private = t.desk == "editor";
    let mut result = if let Some(clip) = clip {
        sqlx::query_scalar(
        "SELECT jsonb_build_object('clipping',r.id,'headline',r.data#>>'{article,headline}',
            'up',(SELECT count(*) FROM press_article_votes WHERE clipping=r.id AND vote='Up' AND at_ms<=$4),
            'down',(SELECT count(*) FROM press_article_votes WHERE clipping=r.id AND vote='Down' AND at_ms<=$4))
         FROM press_records r WHERE r.id=$1 AND r.universe=$2 AND r.epoch=$3 AND r.kind='Clipping' AND r.at_ms<=$4")
        .bind(clip).bind(t.universe).bind(t.epoch).bind(at)
        .fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?
    } else {
        json!({})
    };
    let mut rows:Vec<Value>=sqlx::query_scalar(
        "SELECT jsonb_build_object('id',l.id,'clipping',l.clipping,'headline',c.data#>>'{article,headline}',
            'body',l.body,'passage',l.passage,'signed_by',l.author_name,'may_print',l.may_print,
            'review',CASE WHEN $6 THEN d.disposition END)
         FROM press_reader_letters l JOIN press_records c ON c.id=l.clipping
         LEFT JOIN press_feedback_decisions d ON d.letter=l.id AND d.at_ms<=$3
         WHERE (l.universe,l.epoch)=($1,$2) AND l.at_ms<=$3 AND ($4::uuid IS NULL OR l.clipping=$4)
         AND ($6 OR l.may_print) AND ($5::uuid IS NULL OR (l.at_ms,l.id)<(
           SELECT k.at_ms,k.id FROM press_reader_letters k WHERE k.id=$5 AND (k.universe,k.epoch)=($1,$2)
           AND k.at_ms<=$3 AND ($4::uuid IS NULL OR k.clipping=$4) AND ($6 OR k.may_print)))
         ORDER BY l.at_ms DESC,l.id DESC LIMIT 5")
        .bind(t.universe).bind(t.epoch).bind(at).bind(clip).bind(cursor).bind(private)
        .fetch_all(&mut **tx).await.map_err(db_error)?;
    result["next_before"] = if rows.len() > 4 {
        rows.truncate(4);
        rows[3]["id"].clone()
    } else {
        Value::Null
    };
    result["letters"] = json!(rows);
    Ok(result)
}

pub(super) async fn history(
    tx: &mut Tx<'_>,
    t: &Turn,
    args: &Value,
    at: i64,
) -> Result<Value, StoreError> {
    let scope = tools::string(args, "scope", 20)?;
    if t.desk != "editor" && scope != "paper" && scope != t.desk {
        return Err(StoreError::NotFound);
    }
    let before = args
        .get("before")
        .map(|_| tools::uuid(args, "before"))
        .transpose()?;
    let mut rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',g.id,'scope',desk,'instruction',instruction,'source_letter',letter,
        'active',retired_at IS NULL OR retired_at>$4,'retirement',CASE WHEN retired_at<=$4 THEN retirement END)
        FROM press_editorial_guidance g WHERE universe=$1 AND epoch=$2 AND desk=$3 AND created_at<=$4 AND
        ($5::uuid IS NULL OR (created_at,g.id)<(SELECT k.created_at,k.id FROM press_editorial_guidance k WHERE k.id=$5 AND k.universe=$1 AND k.epoch=$2 AND k.desk=$3 AND k.created_at<=$4))
        ORDER BY created_at DESC,g.id DESC LIMIT 9").bind(t.universe).bind(t.epoch).bind(scope).bind(at).bind(before).fetch_all(&mut **tx).await.map_err(db_error)?;
    let next = if rows.len() > 8 {
        rows.truncate(8);
        rows[7]["id"].clone()
    } else {
        Value::Null
    };
    Ok(json!({"versions":rows,"next_before":next}))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    letter: Uuid,
    disposition: String,
    reason: String,
    instruction: Option<String>,
    lesson: Option<Uuid>,
}

#[derive(FromRow)]
struct BatchLetter {
    id: Uuid,
    clipping: Uuid,
    desk: Option<String>,
    reviewed: bool,
    dispute: Option<Uuid>,
}

// Serialize editorial memory across concurrent productions in a universe.
// The RPC holds a share lock on the staff row; upgrading it in two sessions
// would deadlock. Take the publication fence before the memory mutex.
async fn lock_guidance(tx: &mut Tx<'_>, t: &Turn) -> Result<(), StoreError> {
    sqlx::query(
        "SELECT id FROM press_production WHERE id=$1 AND NOT published AND NOT missed FOR UPDATE",
    )
    .bind(t.production)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?
    .ok_or(StoreError::StaleClaim)?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('press-guidance:' || $1::uuid::text || ':' || $2::uuid::text, 0))")
        .bind(t.universe).bind(t.epoch).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

fn detail(msg: &str) -> StoreError {
    StoreError::PressFiling(msg.to_owned())
}

pub(super) async fn review(
    tx: &mut Tx<'_>,
    t: &Turn,
    args: &Value,
    at: i64,
) -> Result<Value, StoreError> {
    let decisions: Vec<Decision> = serde_json::from_value(args["decisions"].clone())
        .map_err(|_| detail("Provide a decision and reason for each letter in the handoff."))?;
    lock_guidance(tx, t).await?;
    let submitted: BTreeSet<_> = decisions.iter().map(|d| d.letter).collect();
    let batch: Vec<BatchLetter> = sqlx::query_as(
        "SELECT l.id,l.clipping,s.desk,EXISTS(SELECT FROM press_feedback_decisions d WHERE d.letter=l.id) AS reviewed,l.dispute
         FROM press_reader_letters l JOIN press_records c ON c.id=l.clipping LEFT JOIN press_staff s ON s.id=c.credited_staff
         WHERE l.id=ANY($1) AND (l.universe,l.epoch)=($2,$3) AND l.at_ms<=$4")
        .bind(submitted.iter().copied().collect::<Vec<_>>()).bind(t.universe).bind(t.epoch).bind(at)
        .fetch_all(&mut **tx).await.map_err(db_error)?;
    if batch.len() != decisions.len() {
        return Err(detail(
            "Choose distinct, available letter IDs from read_reader_response.",
        ));
    }
    let mut recorded = Vec::new();
    for d in decisions {
        let letter = batch.iter().find(|b| b.id == d.letter).unwrap();
        if letter.reviewed {
            continue;
        }
        let reason = d.reason.trim();
        if reason.is_empty() || reason.chars().count() > 400 {
            return Err(detail(
                "Give each disposition a reason of 1–400 characters.",
            ));
        }
        let mut lesson: Option<Uuid> = None;
        let mut dispute = None;
        match d.disposition.as_str() {
            "paper" | "desk" => {
                let scope = if d.disposition == "paper" {
                    "paper"
                } else {
                    letter.desk.as_deref().ok_or_else(||detail("This house byline has no reporter desk. Use paper guidance or file the letter."))?
                };
                let instruction = d.instruction.as_deref().unwrap_or("").trim();
                if instruction.is_empty() || instruction.chars().count() > 600 {
                    return Err(detail(
                        "Write an actionable cumulative instruction of 1–600 characters.",
                    ));
                }
                let active:Option<Uuid>=sqlx::query_scalar("SELECT id FROM press_editorial_guidance WHERE universe=$1 AND epoch=$2 AND desk=$3 AND retired_at IS NULL FOR UPDATE")
                    .bind(t.universe).bind(t.epoch).bind(scope).fetch_optional(&mut **tx).await.map_err(db_error)?;
                if active != d.lesson {
                    return Err(detail(
                        "Replacing a standing instruction requires its exact current lesson ID. Combine related letters using one promotion, then file or reinforce the others.",
                    ));
                }
                if let Some(old) = active {
                    retire(tx, t, old, reason, at).await?;
                }
                lesson=Some(sqlx::query_scalar(
                    "INSERT INTO press_editorial_guidance(universe,epoch,desk,instruction,letter,created_at) VALUES($1,$2,$3,$4,$5,$6) RETURNING id")
                    .bind(t.universe).bind(t.epoch).bind(scope).bind(instruction).bind(d.letter).bind(at).fetch_one(&mut **tx).await.map_err(db_error)?);
            }
            "reinforce" => {
                let id = d
                    .lesson
                    .ok_or_else(|| detail("Name the standing lesson reinforced by this letter."))?;
                lesson=Some(sqlx::query_scalar("SELECT id FROM press_editorial_guidance WHERE universe=$1 AND epoch=$2 AND (id=$3 OR letter=$3) AND retired_at IS NULL AND created_at<=$4")
                    .bind(t.universe).bind(t.epoch).bind(id).bind(at).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?);
            }
            "investigate" if letter.dispute.is_some() => dispute = letter.dispute,
            "investigate" => {
                // The editorial summary is a lead. Private reader text is never
                // turned into a public quotation or evidence of the allegation.
                let data = json!({"body":"A reader has challenged this clipping. Verify the issue independently before any correction.","author":null,"attribution":"Editorial referral","clipping":letter.clipping,"attachment":null});
                let id:Uuid=sqlx::query_scalar("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES(gen_random_uuid(),$1,$2,'Dispute',$3,$4) RETURNING id")
                    .bind(t.universe).bind(t.epoch).bind(at).bind(data).fetch_one(&mut **tx).await.map_err(db_error)?;
                let story = json!({"title":"Check a reader's factual challenge","handoff":format!("Verify this reader concern independently, then file a linked correction if warranted: {reason}"),"closed":false,
                    "sources":[{"kind":"Clipping","id":letter.clipping},{"kind":"Dispute","id":id}]});
                sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES(gen_random_uuid(),$1,$2,'Story',$3,$4)")
                    .bind(t.universe).bind(t.epoch).bind(at).bind(story).execute(&mut **tx).await.map_err(db_error)?;
                dispute = Some(id);
            }
            "file" => {}
            _ => {
                return Err(detail(
                    "Choose paper, desk, reinforce, investigate or file.",
                ));
            }
        }
        sqlx::query("INSERT INTO press_feedback_decisions(letter,turn_id,disposition,reason,lesson,dispute,at_ms) VALUES($1,$2,$3,$4,$5,$6,$7)")
            .bind(d.letter).bind(t.id).bind(&d.disposition).bind(reason).bind(lesson).bind(dispute).bind(at).execute(&mut **tx).await.map_err(db_error)?;
        recorded.push(json!({"letter":d.letter,"disposition":d.disposition,"lesson":lesson,"dispute":dispute}));
    }
    Ok(json!({"recorded":recorded}))
}

async fn retire(
    tx: &mut Tx<'_>,
    t: &Turn,
    id: Uuid,
    reason: &str,
    at: i64,
) -> Result<(), StoreError> {
    let affected=sqlx::query("UPDATE press_editorial_guidance SET retired_at=$4,retirement=$5 WHERE universe=$1 AND epoch=$2 AND id=$3 AND retired_at IS NULL AND created_at<=$4")
        .bind(t.universe).bind(t.epoch).bind(id).bind(at).bind(reason).execute(&mut **tx).await.map_err(db_error)?.rows_affected();
    if affected != 1 {
        return Err(StoreError::NotFound);
    }
    Ok(())
}

pub(super) async fn retire_tool(
    tx: &mut Tx<'_>,
    t: &Turn,
    args: &Value,
    at: i64,
) -> Result<Value, StoreError> {
    let id = tools::uuid(args, "lesson")?;
    lock_guidance(tx, t).await?;
    retire(tx, t, id, tools::string(args, "reason", 400)?, at).await?;
    Ok(json!({"retired":id}))
}
