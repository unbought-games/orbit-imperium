use super::*;
use tools::{string, uuid};

pub(super) async fn action(
    tx: &mut Tx<'_>,
    t: &Turn,
    name: &str,
    args: &Value,
    now: i64,
) -> Result<Value, StoreError> {
    let Some(_) = t.generation else {
        return Err(StoreError::Conflict);
    };
    if name == "handoff" {
        let summary = string(args, "summary", 8000)?;
        let evidence = args.get("evidence").and_then(Value::as_str).unwrap_or("");
        if let Some(note) = args.get("notebook").and_then(Value::as_str) {
            if matches!(t.purpose.as_str(), "research" | "first_read" | "hear")
                || note.len() > 32000
            {
                return Err(StoreError::Conflict);
            }
            sqlx::query("UPDATE press_staff SET notebook=$2 WHERE id=$1")
                .bind(t.staff)
                .bind(note)
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
        }
        sqlx::query("UPDATE press_turns SET summary=$2,evidence=$3 WHERE id=$1")
            .bind(t.id)
            .bind(summary)
            .bind(evidence)
            .execute(&mut **tx)
            .await
            .map_err(db_error)?;
        if t.purpose == "proof" {
            sqlx::query("UPDATE press_production SET handoff=$2 WHERE id=$1")
                .bind(t.production)
                .bind(summary)
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
        }
        return Ok(json!({"saved":true}));
    }
    let (staff, purpose, cause, parent, assignment) = match name {
        "dispatch" => (
            t.staff,
            "research",
            format!("research:{}", t.staff),
            t.id,
            string(args, "question", 4000)?.to_owned(),
        ),
        "commission" => {
            let staff = uuid(args, "staff")?;
            let question = string(args, "assignment", 6000)?;
            let kind = if args["investigation"] == true {
                "investigation"
            } else {
                "column"
            };
            let pitch:Uuid=sqlx::query_scalar("SELECT id FROM press_turns WHERE production=$1 AND staff=$2 AND purpose='pitch' AND finished")
                .bind(t.production).bind(staff).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
            (
                staff,
                "investigate",
                format!("investigate:{staff}"),
                pitch,
                format!("{kind}: {question}"),
            )
        }
        "return_copy" => {
            let id = uuid(args, "id")?;
            let (staff,author,copy,rev):(Uuid,Uuid,Value,i32)=sqlx::query_as("SELECT w.staff,w.id,c.copy,c.revision FROM press_filed_copy c JOIN press_turns w ON w.id=c.author_turn_id WHERE w.production=$1 AND c.id=$2")
                .bind(t.production).bind(id).fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
            let question = string(args, "assignment", 4000)?;
            (
                staff,
                "revise",
                format!("revise:{id}:{rev}"),
                author,
                format!(
                    "Revise draft {id}, revision {rev}, with edit_copy. Editor: {question}\n{copy}"
                ),
            )
        }
        _ => return Err(StoreError::Conflict),
    };
    let stage = match purpose {
        "research" => "meeting",
        "investigate" => "reporting",
        _ => "writing",
    };
    let result=sqlx::query("INSERT INTO press_turns(production,staff,stage,purpose,cause,parent,assignment,available_at)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING")
         .bind(t.production).bind(staff).bind(stage).bind(purpose).bind(cause).bind(parent).bind(assignment).bind(now)
         .execute(&mut **tx).await.map_err(db_error)?;
    Ok(json!({"created":result.rows_affected()==1,"staff":staff}))
}

const MINUTE: i64 = 60_000;

impl PgStore {
    /// Only this clock runs in the deployed worker. Never drain old deadlines,
    /// legacy turns, rehearsal turns or an earlier incarnation of a universe.
    pub async fn newsroom_tick(&self, u: UniverseId, now: i64) -> Result<Option<Turn>, StoreError> {
        let mut tx = self.worker_pool()?.begin().await.map_err(db_error)?;
        let Some((epoch,generation,first,enabled,publication)):Option<(Uuid,Uuid,i64,bool,bool)>=sqlx::query_as(
            "SELECT a.epoch,a.generation,a.first_deadline,a.enabled AND a.paused IS NULL,a.publication
             FROM press_activation a JOIN universes u ON (u.id,u.epoch)=(a.universe,a.epoch)
             WHERE a.universe=$1 FOR SHARE OF a")
            .bind(u.0).fetch_optional(&mut *tx).await.map_err(db_error)? else {return Ok(None)};
        if now >= first {
            let due: Option<(Uuid, i64)> = sqlx::query_as(
                "SELECT id,deadline FROM press_production
                WHERE universe=$1 AND epoch=$2 AND generation=$3 AND deadline BETWEEN $4 AND $5
                AND NOT (rehearsal OR published OR missed OR superseded)
                ORDER BY deadline LIMIT 1 FOR UPDATE",
            )
            .bind(u.0)
            .bind(epoch)
            .bind(generation)
            .bind(first)
            .bind(now)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?;
            if let Some((id, d)) = due {
                // Noon is a print slot, not the start of a backlog. A restart
                // outside its minute must never send delayed notices.
                if publication && now - d < MINUTE {
                    publishing::close_authorized(&mut tx, u, id).await?;
                } else {
                    sqlx::query("UPDATE press_production SET missed=true,close_detail=jsonb_build_object('reason','missed_window') WHERE id=$1")
                        .bind(id).execute(&mut *tx).await.map_err(db_error)?;
                }
                tx.commit().await.map_err(db_error)?;
                return Ok(None);
            }
        }
        let deadline = orbit_application::newspaper::next_press_time(now);
        if !enabled || deadline < first || deadline - now > 240 * MINUTE {
            return Ok(None);
        }
        let inserted:Option<Uuid>=sqlx::query_scalar("INSERT INTO press_production(universe,epoch,deadline,generation,opened_at,controls,phase)
            SELECT universe,epoch,$3,generation,$4,controls,'discover' FROM press_activation
            WHERE universe=$1 AND epoch=$2 AND generation=$5 AND $4::bigint<=$3::bigint-9000000
            ON CONFLICT DO NOTHING RETURNING id")
            .bind(u.0).bind(epoch).bind(deadline).bind(now).bind(generation).fetch_optional(&mut *tx).await.map_err(db_error)?;
        let Some((id,phase)):Option<(Uuid,String)>=sqlx::query_as("SELECT id,phase FROM press_production
            WHERE universe=$1 AND epoch=$2 AND generation=$3 AND deadline=$4 AND NOT (published OR missed OR rehearsal OR superseded)
            FOR UPDATE SKIP LOCKED")
            .bind(u.0).bind(epoch).bind(generation).bind(deadline).fetch_optional(&mut *tx).await.map_err(db_error)? else {return Ok(None)};
        if inserted.is_some() {
            for (desk, byline, persona) in STAFF {
                sqlx::query(
                    "INSERT INTO press_staff(universe,epoch,desk,byline,persona,hired_at)
                    VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING",
                )
                .bind(u.0)
                .bind(epoch)
                .bind(desk)
                .bind(byline)
                .bind(persona)
                .bind(now)
                .execute(&mut *tx)
                .await
                .map_err(db_error)?;
            }
            crate::press_evidence::release::open(&mut tx, id, now).await?;
            sqlx::query("INSERT INTO press_turns(production,staff,purpose,cause,available_at,assignment)
                SELECT $1,id,'discover','discover:'||desk,$4,'Investigate independently. Dispatch a researcher early, then make your own discovery before hearing back.'
                FROM press_staff WHERE universe=$2 AND epoch=$3 AND dismissed_at IS NULL AND desk IN ('editor','community','diplomacy','salvage')")
                .bind(id).bind(u.0).bind(epoch).bind(now).execute(&mut *tx).await.map_err(db_error)?;
        } else {
            advance(&mut tx, id, &phase, now, deadline).await?;
        }
        tx.commit().await.map_err(db_error)?;
        self.press_claim_for(u, now, Some(deadline)).await
    }
}

// Every child has its own immutable assignment and checkpoint chain. Only
// explicit continuations inherit their own earlier conversation.
async fn advance(
    tx: &mut Tx<'_>,
    id: Uuid,
    phase: &str,
    now: i64,
    d: i64,
) -> Result<(), StoreError> {
    // A late provider result may still be billed. Retire its authority before
    // scheduling a new assignment. Keep the receipt for reconciliation.
    sqlx::query("UPDATE press_turns w SET failures=3,lease_token=NULL,lease_until=NULL,last_failure='unconfirmed_round'
        WHERE w.production=$1 AND NOT w.finished AND w.failures<3 AND w.pending IS NULL
        AND (w.lease_until IS NULL OR w.lease_until<=clock_timestamp())
        AND EXISTS(SELECT FROM press_rounds r WHERE r.turn_id=w.id AND r.outcome IN ('uncertain','pending'))")
        .bind(id).execute(&mut **tx).await.map_err(db_error)?;
    if matches!(
        phase,
        "contacts" | "write" | "first_read" | "proof" | "done" | "empty"
    ) {
        sqlx::query("INSERT INTO press_turns(production,staff,stage,purpose,cause,available_at,assignment)
            SELECT p.id,s.id,CASE WHEN $2<p.deadline-7200000 THEN 'reporting' ELSE 'writing' END,'mail','mail:'||s.id||':'||last.at_ms,$2,'Check your new replies and private_mail. Hand off any material change or correction. Never publish a private reply.'
            FROM press_production p JOIN press_staff s ON s.universe=p.universe AND s.epoch=p.epoch AND s.dismissed_at IS NULL
            CROSS JOIN LATERAL (SELECT max(at_ms) at_ms FROM (
             SELECT at_ms FROM press_records WHERE universe=p.universe AND epoch=p.epoch AND kind='Reply' AND data->>'staff'=s.id::text
             UNION ALL SELECT at_ms FROM press_private_mail WHERE universe=p.universe AND epoch=p.epoch AND staff=s.id) m
             WHERE at_ms>=coalesce((SELECT max(old.deadline) FROM press_production old
                WHERE old.universe=p.universe AND old.epoch=p.epoch AND old.generation=p.generation AND old.deadline<p.deadline),p.opened_at)
                AND at_ms<=$2) last
            WHERE p.id=$1 AND last.at_ms IS NOT NULL AND NOT EXISTS(SELECT FROM press_turns w WHERE w.production=p.id AND w.staff=s.id AND w.purpose='mail' AND NOT w.finished AND w.failures<3)
            ON CONFLICT DO NOTHING").bind(id).bind(now).execute(&mut **tx).await.map_err(db_error)?;
    }
    if matches!(phase, "contacts" | "write" | "done" | "empty") {
        sqlx::query("INSERT INTO press_turns(production,staff,stage,purpose,cause,available_at,assignment)
            SELECT $1,s.id,CASE WHEN $2<p.deadline-7200000 THEN 'reporting' ELSE 'writing' END,'contacts','review:'||max(c.proposed_at),$2,
                'Review only new proposals following a reply. Never chase silence or ask a second unrelated question.'
            FROM press_production p JOIN press_staff s ON s.universe=p.universe AND s.epoch=p.epoch AND s.dismissed_at IS NULL AND s.desk='editor'
            JOIN press_contact_proposals c ON c.production=p.id WHERE p.id=$1 AND c.decision IS NULL
            AND c.proposed_at>(SELECT max(available_at) FROM press_turns WHERE production=p.id AND purpose='contacts')
            GROUP BY p.id,s.id ON CONFLICT DO NOTHING").bind(id).bind(now).execute(&mut **tx).await.map_err(db_error)?;
    }
    let busy:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM press_turns WHERE production=$1 AND NOT finished AND failures<3)")
        .bind(id).fetch_one(&mut **tx).await.map_err(db_error)?;
    if busy {
        return Ok(());
    }
    let next = match phase {
        "discover" => "pitch",
        "pitch" => "hear",
        "hear" => "assign",
        "assign" => "investigate",
        "investigate" if now >= d - 150 * MINUTE => "contacts",
        "contacts" if now >= d - 120 * MINUTE => "write",
        "write" => {
            // No writer can still file once the phase is idle. Do not pay
            // for a cold read or a proof of an empty paper.
            let filed: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT FROM press_filed_copy c
                JOIN press_turns t ON t.id=c.author_turn_id WHERE t.production=$1)",
            )
            .bind(id)
            .fetch_one(&mut **tx)
            .await
            .map_err(db_error)?;
            if filed { "first_read" } else { "empty" }
        }
        "first_read" => "proof",
        "proof" | "done" => {
            let reread:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM press_turns t WHERE t.production=$1 AND t.purpose IN ('revise','mail')
                AND t.finished AND NOT EXISTS(SELECT FROM press_turns e WHERE e.production=$1 AND e.purpose='proof' AND e.available_at>t.available_at))")
                .bind(id).fetch_one(&mut **tx).await.map_err(db_error)?;
            if reread {
                "proof"
            } else if phase == "proof" {
                "done"
            } else {
                return Ok(());
            }
        }
        _ => return Ok(()),
    };
    sqlx::query("UPDATE press_production SET phase=$2 WHERE id=$1")
        .bind(id)
        .bind(next)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    if matches!(next, "investigate" | "done" | "empty") {
        return Ok(());
    }
    if matches!(next, "pitch" | "write") {
        let (previous, stage) = if next == "pitch" {
            ("discover", "meeting")
        } else {
            ("investigate", "writing")
        };
        sqlx::query("INSERT INTO press_turns(production,staff,stage,purpose,cause,available_at,parent,assignment)
            SELECT $1,t.staff,$2,$3,$3||':'||t.staff,$4,t.id,
              CASE WHEN $3='pitch' THEN 'Verify the research yourself. Give a spoken pitch and separate evidence. Editor: record your own desk report before pitches.'
              ELSE t.assignment END
            FROM press_turns t JOIN press_staff s ON s.id=t.staff WHERE t.production=$1 AND t.purpose=$5 AND t.finished
            AND ($3='pitch' OR s.desk<>'editor') ON CONFLICT DO NOTHING")
            .bind(id).bind(stage).bind(next).bind(now).bind(previous).execute(&mut **tx).await.map_err(db_error)?;
        return Ok(());
    }
    let (stage, assignment) = match next {
        "hear" => (
            "meeting",
            "Hear the pitches. Save your first reaction before seeing their evidence.",
        ),
        "assign" => (
            "reporting",
            "Verify the strongest stories and objections. Commission each chosen reporter once with their question, sources and credits. Set investigation true for a fresh writing context.",
        ),
        "contacts" => (
            "reporting",
            "Review contact proposals for clarity, timing and safety. Choose only essential requests, if any. Reject bundled demands, tactical information or hidden asks. Prefer a fair right of reply.",
        ),
        "first_read" => (
            "writing",
            "Read this clean paper as a newcomer. Save your first reaction, what convinced you and where you lost the thread.",
        ),
        "proof" => (
            "writing",
            "Read list_copy and checks. Verify sources and privacy. Return problems to the author. Save the exact approved order with select_for_edition, choose art, and hand off shared leads.",
        ),
        _ => return Err(StoreError::CorruptData),
    };
    sqlx::query("INSERT INTO press_turns(production,staff,stage,purpose,cause,available_at,parent,assignment)
        SELECT $1,t.staff,$2,$3,$3||':'||$4::bigint,$4,
        CASE WHEN $3='proof' THEN (SELECT id FROM press_turns WHERE production=$1 AND purpose IN ('first_read','proof') ORDER BY available_at DESC LIMIT 1)
        WHEN $3='assign' THEN (SELECT id FROM press_turns WHERE production=$1 AND purpose='hear') END,$5
        FROM press_turns t JOIN press_staff s ON s.id=t.staff WHERE t.production=$1 AND t.purpose='discover' AND s.desk='editor' ON CONFLICT DO NOTHING")
        .bind(id).bind(stage).bind(next).bind(now).bind(assignment).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

pub(super) async fn packet(tx: &mut Tx<'_>, t: &Turn, at: i64) -> Result<Value, StoreError> {
    let mut packet = json!({"assignment":t.assignment,"stage":t.stage,"deadline":t.deadline});
    let purpose = t.purpose.as_str();
    if purpose == "first_read" {
        packet["clean_copy"]=sqlx::query_scalar("SELECT coalesce(jsonb_agg((c.copy-'sources'-'quotes'-'corrects') ORDER BY c.filed_at,c.id),'[]') FROM press_filed_copy c JOIN press_turns w ON w.id=c.author_turn_id WHERE w.production=$1")
            .bind(t.production).fetch_one(&mut **tx).await.map_err(db_error)?;
        packet["ads"]=sqlx::query_scalar("SELECT coalesce(jsonb_agg(r.data ORDER BY r.at_ms,r.id),'[]') FROM press_placements a JOIN press_records r ON r.id=a.source WHERE a.universe=$1 AND a.epoch=$2 AND a.closes_at=$3 AND r.at_ms<=$4")
            .bind(t.universe).bind(t.epoch).bind(t.deadline).bind(at).fetch_one(&mut **tx).await.map_err(db_error)?;
        return Ok(packet);
    }
    if purpose == "hear" {
        packet["pitches"]=sqlx::query_scalar("SELECT coalesce(jsonb_object_agg(s.byline,w.summary),'{}') FROM press_turns w JOIN press_staff s ON s.id=w.staff WHERE w.production=$1 AND w.purpose='pitch' AND w.finished")
            .bind(t.production).fetch_one(&mut **tx).await.map_err(db_error)?;
        return Ok(packet);
    }
    packet["release"] = crate::press_evidence::release::digest(tx, t.production).await?;
    if purpose == "research" {
        return Ok(packet);
    }
    packet["notebook"] =
        sqlx::query_scalar::<_, String>("SELECT notebook FROM press_staff WHERE id=$1")
            .bind(t.staff)
            .fetch_one(&mut **tx)
            .await
            .map_err(db_error)?
            .into();
    packet["handoffs"]=sqlx::query_scalar("SELECT coalesce(jsonb_agg(jsonb_build_object('byline',s.byline,'staff',s.id,'step',w.purpose,'summary',w.summary,'evidence',w.evidence) ORDER BY w.available_at,w.id),'[]')
        FROM press_turns w JOIN press_staff s ON s.id=w.staff
        WHERE w.production=$1 AND w.finished AND (
          ($3='pitch' AND w.staff=$2 AND w.purpose IN ('discover','research'))
          OR ($3='assign' AND w.purpose IN ('pitch','hear'))
          OR ($3='investigate' AND w.staff=$2 AND w.purpose='pitch')
          OR ($3 IN ('write','revise') AND w.staff=$2 AND w.purpose IN ('investigate','mail'))
          OR ($3='proof' AND w.purpose IN ('assign','investigate','write','revise','first_read','proof','mail')))")
        .bind(t.production).bind(t.staff).bind(purpose).fetch_one(&mut **tx).await.map_err(db_error)?;
    if purpose == "discover" {
        packet["previous"]=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('number',e.number,'published',e.closes_at,'headlines',jsonb_path_query_array(e.edition,'$.articles[*].headline'),'shared',p.handoff)
            FROM press_editions e LEFT JOIN press_production p ON p.universe=e.universe AND p.epoch=e.epoch AND p.deadline=e.closes_at AND p.published
            WHERE e.universe=$1 AND e.epoch=$2 AND e.closes_at<$3 ORDER BY e.closes_at DESC LIMIT 1")
            .bind(t.universe).bind(t.epoch).bind(t.deadline).fetch_optional(&mut **tx).await.map_err(db_error)?.unwrap_or_default();
        packet["inbox"]=sqlx::query_scalar("SELECT coalesce(jsonb_agg(v),'[]') FROM
            (SELECT id,kind,at_ms,left(data::text,700) excerpt FROM press_records WHERE universe=$1 AND epoch=$2 AND kind IN ('Tip','Ad','Dispute','Reply') AND at_ms<=$3 ORDER BY at_ms DESC,id DESC LIMIT 12) v")
            .bind(t.universe).bind(t.epoch).bind(at).fetch_one(&mut **tx).await.map_err(db_error)?;
        packet["letters"] = feedback::handoff(tx, t, at).await?;
    }
    Ok(packet)
}

impl PgStore {
    pub async fn newsroom_continuation(&self, t: &Turn) -> Result<Option<Value>, StoreError> {
        // Pitch and investigation already receive their source keys and
        // evidence in packet(). Carrying discovery transcripts across both
        // stages rebills large tool results and crowds out the writing budget.
        if t.generation.is_none()
            || !matches!(t.purpose.as_str(), "assign" | "write" | "revise" | "proof")
            || (t.purpose == "write" && t.assignment.starts_with("investigation:"))
        {
            return Ok(None);
        }
        sqlx::query_scalar("SELECT parent.history FROM press_turns w JOIN press_turns parent ON parent.id=w.parent AND parent.staff=w.staff AND parent.production=w.production
            WHERE w.id=$1 AND parent.finished AND jsonb_array_length(parent.history)>0")
            .bind(t.id).fetch_optional(&self.pool).await.map_err(db_error)
    }
}
