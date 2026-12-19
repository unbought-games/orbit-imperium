//! One transactional decision per candidate, across all staff and channels.
//! Neither the writer nor a model's tool-call ID owns a delivery allowance.
use super::*;
use crate::press_worker::Turn;
use serde::Deserialize;
use sqlx::FromRow;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    player: Uuid,
    story: Option<Uuid>,
    clipping: Option<Uuid>,
    interview: Option<Uuid>,
    personal: bool,
    body: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    proposal: Uuid,
}

#[derive(FromRow)]
struct Candidate {
    staff: Uuid,
    byline: String,
    player: Uuid,
    story: Option<Uuid>,
    clipping: Option<Uuid>,
    interview: Option<Uuid>,
    personal: bool,
    body: String,
    proposed_at: i64,
    decision: Option<Value>,
}

fn parse<T: DeserializeOwned>(args: &Value) -> Result<T, StoreError> {
    serde_json::from_value(args.clone())
        .map_err(|e| StoreError::PressFiling(format!("Check the contact fields: {e}")))
}

pub(crate) async fn contact_tool(
    tx: &mut Tx<'_>,
    t: &Turn,
    at: i64,
    tool: &str,
    args: &Value,
) -> Result<Value, StoreError> {
    // The caller locks the production before invoking a tool. Acquire the
    // player submission gate in the same order as the printer. Re-read the
    // clock after all waits, and keep the activation lock until commit.
    scope(tx, UniverseId(t.universe), Epoch(t.epoch)).await?;
    let gate:Option<(Uuid,bool,i32)>=sqlx::query_as("SELECT a.generation,a.delivery,a.contact_limit::int
        FROM press_production p
        JOIN press_activation a ON (a.universe,a.epoch,a.generation)=(p.universe,p.epoch,p.generation)
        JOIN press_turns w ON w.production=p.id JOIN press_staff s ON s.id=w.staff
        WHERE p.id=$1 AND p.universe=$2 AND p.epoch=$3 AND p.deadline=$4
          AND a.enabled AND a.intake AND a.paused IS NULL AND a.generation=$11 AND p.deadline>=a.first_deadline AND NOT p.superseded AND NOT p.rehearsal AND NOT p.published AND NOT p.missed
          AND w.id=$5 AND w.staff=$6 AND w.purpose=$7 AND w.stage=$8 AND w.purpose<>'research'
          AND w.lease_token=$9 AND w.lease_until>clock_timestamp() AND NOT w.finished
          AND s.universe=p.universe AND s.epoch=p.epoch AND s.desk=$10 AND s.dismissed_at IS NULL
        FOR SHARE OF a")
        .bind(t.production).bind(t.universe).bind(t.epoch).bind(t.deadline)
        .bind(t.id).bind(t.staff).bind(&t.purpose).bind(&t.stage).bind(t.token).bind(&t.desk).bind(t.generation)
        .fetch_optional(&mut **tx).await.map_err(db_error)?;
    let Some((generation, delivery, limit)) = gate else {
        return Ok(json!({"suppressed":"inactive"}));
    };
    let at = at.max(now(tx).await?);
    if at >= t.deadline {
        return Err(StoreError::StaleClaim);
    }
    if tool == "private_mail" {
        let mail:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object(
            'player',m.player,'interview',m.interview,'at',m.at_ms,'private_body',m.body,
            'clipping',p.clipping,'declined',n.declined_at IS NOT NULL)
            FROM press_private_mail m JOIN press_notices n ON n.subject=m.interview
            AND n.player=m.player AND n.kind='Interview' AND n.universe=m.universe AND n.epoch=m.epoch
            LEFT JOIN press_personal_threads p ON p.id=m.interview
            WHERE m.universe=$1 AND m.epoch=$2 AND m.staff=$3 AND m.at_ms<=$4
            ORDER BY m.at_ms DESC,m.id LIMIT 20")
            .bind(t.universe).bind(t.epoch).bind(t.staff).bind(at)
            .fetch_all(&mut **tx).await.map_err(db_error)?;
        return Ok(json!({"private_not_for_attribution_or_publication":mail}));
    }
    if !delivery
        || limit <= 0
        || at < t.deadline - 240 * 60_000
        || (tool != "propose_contact" && at < t.deadline - 150 * 60_000)
        || !matches!(t.stage.as_str(), "reporting" | "writing")
    {
        return Ok(json!({"suppressed":"delivery_closed"}));
    }
    if tool == "propose_contact" && t.desk != "editor" {
        return propose(tx, t, at, generation, parse(args)?).await;
    }
    if t.desk != "editor" || t.purpose != "contacts" {
        return Err(StoreError::Conflict);
    }
    match tool {
        "review_contacts" => {
            let after: Option<Uuid> = parse(args.get("after").unwrap_or(&Value::Null))?;
            let mut rows:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('proposal',c.id,'byline',s.byline,
                'player',c.player,'story',c.story,'clipping',c.clipping,'interview',c.interview,'personal',c.personal,
                'body',c.body) FROM press_contact_proposals c JOIN press_staff s ON c.staff=s.id
                WHERE c.production=$1 AND c.generation=$2 AND c.decision IS NULL AND c.proposed_at<=$3 AND s.dismissed_at IS NULL
                AND ($4::uuid IS NULL OR (c.proposed_at,c.id)>(SELECT proposed_at,id FROM press_contact_proposals WHERE production=$1 AND id=$4))
                ORDER BY c.proposed_at,c.id LIMIT 26")
                .bind(t.production).bind(generation).bind(at).bind(after)
                .fetch_all(&mut **tx).await.map_err(db_error)?;
            let more = rows.len() > 25;
            rows.truncate(25);
            let next = if more {
                rows.last().map(|row| &row["proposal"])
            } else {
                None
            };
            Ok(json!({"proposals":rows,"next_after":next}))
        }
        "select_contact" => {
            select(
                tx,
                t,
                at,
                generation,
                limit,
                parse::<Selection>(args)?.proposal,
            )
            .await
        }
        _ => Err(StoreError::Conflict),
    }
}

async fn propose(
    tx: &mut Tx<'_>,
    t: &Turn,
    at: i64,
    generation: Uuid,
    c: Proposal,
) -> Result<Value, StoreError> {
    if !clear_message(&c.body, c.personal) {
        return Ok(json!({"suppressed":"unclear_or_multiple_requests"}));
    }
    if !c.personal
        && (t.stage != "reporting" || c.story.is_none() || at >= t.deadline - 120 * 60_000)
    {
        return Ok(json!({"suppressed":"outside_reporting_window_or_no_story"}));
    }
    for (id, kind) in [(c.story, DeskKind::Story), (c.clipping, DeskKind::Clipping)] {
        if let Some(id) = id {
            let r = record(tx, UniverseId(t.universe), Epoch(t.epoch), kind, id).await?;
            if r.at > at || r.data["closed"] == true {
                return Err(StoreError::Conflict);
            }
        }
    }
    let (id,decision):(Uuid,Option<Value>)=sqlx::query_as(
        "INSERT INTO press_contact_proposals AS old(production,generation,staff,player,proposed_at,story,clipping,interview,personal,body)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
        ON CONFLICT(production,staff,player,body) DO UPDATE SET decision=CASE
          WHEN (old.story,old.clipping,old.interview,old.personal) IS DISTINCT FROM
               (excluded.story,excluded.clipping,excluded.interview,excluded.personal)
          THEN coalesce(old.decision,jsonb_build_object('suppressed','changed_intent')) ELSE old.decision END
        RETURNING id,CASE WHEN (story,clipping,interview,personal) IS DISTINCT FROM ($6,$7,$8,$9)
          THEN jsonb_build_object('suppressed','changed_intent') ELSE decision END")
        .bind(t.production).bind(generation).bind(t.staff).bind(c.player).bind(at).bind(c.story)
        .bind(c.clipping).bind(c.interview).bind(c.personal).bind(&c.body)
        .fetch_one(&mut **tx).await.map_err(db_error)?;
    Ok(decision.unwrap_or_else(|| json!({"proposal":id,"pending_review":true})))
}

async fn select(
    tx: &mut Tx<'_>,
    t: &Turn,
    at: i64,
    generation: Uuid,
    limit: i32,
    id: Uuid,
) -> Result<Value, StoreError> {
    let c:Candidate=sqlx::query_as("SELECT c.*,s.byline FROM press_contact_proposals c
        JOIN press_staff s ON s.id=c.staff AND s.universe=$4 AND s.epoch=$5 AND s.dismissed_at IS NULL AND s.desk<>'editor'
        WHERE c.production=$1 AND c.generation=$2 AND c.id=$3
        FOR UPDATE OF c FOR SHARE OF s")
        .bind(t.production).bind(generation).bind(id).bind(t.universe).bind(t.epoch)
        .fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
    if let Some(result) = c.decision {
        return Ok(result);
    }
    // Selection must follow an independent read of the exact text in this
    // editorial session, even when a writer supplies a known proposal ID.
    let reviewed: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT FROM press_tool_receipts
        WHERE turn_id=$1 AND tool='review_contacts' AND result->'proposals' @> $2::jsonb)",
    )
    .bind(t.id)
    .bind(
        json!([{"proposal":id,"body":c.body,"player":c.player,"personal":c.personal,
            "story":c.story,"clipping":c.clipping,"interview":c.interview}]),
    )
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    if !reviewed {
        return Err(StoreError::PressFiling(
            "Read the exact proposal with review_contacts before selecting it.".into(),
        ));
    }
    let sent: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM press_contact_proposals c JOIN press_production p ON p.id=c.production
        WHERE p.universe=$1 AND p.epoch=$2 AND p.deadline=$3 AND c.sent_at IS NOT NULL",
    )
    .bind(t.universe).bind(t.epoch).bind(t.deadline)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    let at = at.max(now(tx).await?);
    let suppression = if sent >= i64::from(limit) {
        Some("edition_limit".to_owned())
    } else if at >= t.deadline
        || c.proposed_at > at
        || c.proposed_at < t.deadline - 240 * 60_000
        || (!c.personal
            && (at >= t.deadline - 120 * 60_000 || t.stage != "reporting" || c.story.is_none()))
    {
        Some("expired".to_owned())
    } else if !clear_message(&c.body, c.personal) {
        Some("unclear_or_multiple_requests".to_owned())
    } else {
        sqlx::query_scalar::<_, Option<String>>(include_str!("eligibility.sql"))
            .bind(t.universe)
            .bind(t.epoch)
            .bind(c.player)
            .bind(c.interview)
            .bind(c.staff)
            .bind(t.production)
            .bind(at)
            .bind(t.deadline)
            .bind(c.story)
            .bind(c.proposed_at)
            .fetch_one(&mut **tx)
            .await
            .map_err(db_error)?
    };
    let (decision, thread) = if let Some(reason) = suppression {
        (json!({"suppressed":reason}), None)
    } else {
        let thread = deliver(tx, t, at, &c).await?;
        (json!({"delivered":true,"interview":thread}), Some(thread))
    };
    sqlx::query("UPDATE press_contact_proposals SET decision=$2,sent_at=$3,thread=$4 WHERE id=$1")
        .bind(id)
        .bind(&decision)
        .bind(thread.map(|_| at))
        .bind(thread)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(decision)
}

async fn deliver(tx: &mut Tx<'_>, t: &Turn, at: i64, c: &Candidate) -> Result<Uuid, StoreError> {
    let u = UniverseId(t.universe);
    let e = Epoch(t.epoch);
    let player = PlayerId(c.player);
    if let Some(thread) = c.interview {
        // Refresh the same thread, never emit an additional Interview notice.
        let updated = sqlx::query(
            "UPDATE press_notices SET read_at=NULL,sequence=DEFAULT
            WHERE universe=$1 AND epoch=$2 AND player=$3 AND subject=$4 AND kind='Interview'
            AND declined_at IS NULL AND archived_at IS NULL",
        )
        .bind(t.universe)
        .bind(t.epoch)
        .bind(c.player)
        .bind(thread)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
        if updated.rows_affected() != 1 {
            return Err(StoreError::Conflict);
        }
        crate::updates::invalidate_viewer(tx, u, e, player).await?;
        return Ok(thread);
    }
    let id = if c.personal {
        sqlx::query_scalar("INSERT INTO press_personal_threads(universe,epoch,staff,player,clipping,deadline,from_player,body)
            VALUES ($1,$2,$3,$4,$5,$6,false,$7) RETURNING id")
            .bind(t.universe).bind(t.epoch).bind(c.staff).bind(c.player).bind(c.clipping).bind(t.deadline).bind(&c.body)
            .fetch_one(&mut **tx).await.map_err(db_error)?
    } else {
        let name = player_name(tx, u, player).await?;
        insert(
            tx,
            u,
            e,
            DeskKind::Interview,
            at,
            json!({"staff":c.staff,"byline":c.byline,"story":c.story,
            "player":player,"player_name":name,"question":c.body,"deadline":t.deadline,
            "production":t.production,"clipping":c.clipping}),
        )
        .await?
    };
    notice(tx, u, e, player, id, "Interview", at).await?;
    Ok(id)
}

// Reject obvious lists, multiple demands, solicitation disguised as a note,
// targeting data and links before a candidate can reach the editor. The editor
// must still read the exact text in context before selecting it.
fn clear_message(body: &str, personal: bool) -> bool {
    if text(body, 320).is_err()
        || body.trim() != body
        || body.contains(['\n', '\r', '\t', ';', ':', '？', '⁇', '¿'])
        || body.contains("www.")
        || body.contains("://")
        || body.contains("**")
    {
        return false;
    }
    let lower = body.to_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|word| !word.is_empty())
        .collect();
    let sensitive = [
        "coordinates",
        "eta",
        "password",
        "passwords",
        "inventory",
        "manifests",
    ];
    if words.len() > 55 || words.iter().any(|w| sensitive.contains(w)) {
        return false;
    }
    let asks = [
        "what", "why", "where", "when", "who", "whose", "how", "which", "whether",
    ];
    let interrogatives = words.iter().filter(|word| asks.contains(word)).count();
    let requests = [
        "explain",
        "clarify",
        "confirm",
        "describe",
        "provide",
        "list",
        "tell",
        "send",
        "specify",
        "respond",
        "share",
        "forward",
        "supply",
        "reveal",
        "disclose",
        "reply",
        "elaborate",
        "identify",
        "name",
        "detail",
        "outline",
        "give",
        "justify",
    ];
    let indirect = [
        "can you",
        "could you",
        "would you",
        "will you",
        "do you",
        "did you",
        "let me know",
        "your take",
        "your thoughts",
        "i need",
        "i want to know",
        "i'd like to know",
    ];
    let contains_request = |text: &str| {
        text.split(|ch: char| !ch.is_alphabetic())
            .any(|word| requests.contains(&word))
            || indirect.iter().any(|s| text.contains(s))
    };
    if personal {
        return !body.contains('?') && interrogatives == 0 && !contains_request(&lower);
    }
    if !body.ends_with('?')
        || body.matches('?').count() != 1
        || interrogatives > 1
        || words.len() < 10
    {
        return false;
    }
    let Some((context, question)) = lower.rsplit_once(['.', '!']) else {
        return false;
    };
    if ![
        "covering",
        "reporting",
        "writing",
        "paper",
        "story",
        "article",
        "piece",
        "record",
        "column",
    ]
    .iter()
    .any(|s| context.contains(s))
    {
        return false;
    }
    if contains_request(context) {
        return false;
    }
    let question = question.trim();
    if question
        .split_whitespace()
        .filter(|w| requests.contains(w))
        .count()
        > 1
    {
        return false;
    }
    let Some(first) = question.split_whitespace().next() else {
        return false;
    };
    (asks.contains(&first)
        || matches!(
            first,
            "can"
                | "could"
                | "would"
                | "do"
                | "did"
                | "is"
                | "was"
                | "were"
                | "are"
                | "will"
                | "have"
                | "had"
        ))
        && ![" and ", " or ", " also ", ",", " plus "]
            .iter()
            .any(|s| question.contains(s))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_questionnaire_in_one_envelope() {
        assert!(clear_message(
            "I’m covering the raid on your alliance mate before they left. What would you like readers to know about it?",
            false
        ));
        assert!(clear_message(
            "Thanks for the tip. I nearly missed the convoy.",
            true
        ));
        assert!(clear_message(
            "I'm writing about the timing of the raid. Would you like to share your account?",
            false
        ));
        for body in [
            "I'm writing about the raid. Explain the timing. What were you after?",
            "I'm covering your raid. Why did you attack and what did you take?",
            "I'm writing about the raid. Were you out for revenge? Was it planned?",
            "I'm reporting on the raid at 1:2:3. What was the plan?",
            "What's up?",
        ] {
            assert!(!clear_message(body, false), "{body}");
        }
        for note in [
            "Let me know your side.",
            "Could you give me a statement.",
            "Tell me all about your attack.",
            "What happened?",
        ] {
            assert!(!clear_message(note, true), "{note}");
        }
    }
}
