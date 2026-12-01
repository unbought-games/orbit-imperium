use super::tools::uuid;
use super::*;
use orbit_application::newspaper::{DeskAction, DeskKind, DeskSearch, NEWSPAPER_ART};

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
            let mut q: DeskSearch =
                serde_json::from_value(args.clone()).map_err(|_| StoreError::Conflict)?;
            q.limit = Some(q.limit.unwrap_or(8).min(20));
            let until = now.min(t.deadline).saturating_add(1);
            q.until = Some(q.until.unwrap_or(until).min(until));
            return Ok(json!(self.press_search(u, e, q).await?));
        }
        if name == "read_record" {
            let kind: DeskKind =
                serde_json::from_value(args["kind"].clone()).map_err(|_| StoreError::Conflict)?;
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
        let action: DeskAction =
            serde_json::from_value(action).map_err(|_| StoreError::Conflict)?;
        Ok(json!(
            crate::newspaper::press_desk_mutate(
                tx,
                u,
                e,
                t.staff,
                command,
                now.min(t.deadline),
                action
            )
            .await?
        ))
    }

    /// A bounded digest starts a fresh context. Only the public newsroom record
    /// projection is included; source-account mappings stay outside this boundary.
    pub async fn press_handoff(&self, t: &Turn, known_at: i64) -> Result<Value, StoreError> {
        let records:Vec<Value>=sqlx::query_scalar("SELECT jsonb_build_object('id',r.id,'kind',r.kind,'at',r.at_ms,'revision',r.revision,'excerpt',left(r.data::text,760))
            FROM unnest(ARRAY['Tip','Dispute','Story','Note','Interview','Reply','Clipping','Ad']) k(kind)
            CROSS JOIN LATERAL (SELECT id,kind,at_ms,revision,data FROM press_records
                WHERE universe=$1 AND epoch=$2 AND kind=k.kind AND at_ms<=$3 ORDER BY at_ms DESC,id LIMIT 4) r
            ORDER BY r.at_ms DESC,r.id")
            .bind(t.universe).bind(t.epoch).bind(known_at).fetch_all(&self.pool).await.map_err(db_error)?;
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
                  "brief":t.brief,"previous_front_page":prior,"recent_newsroom_records":records,"cleared_illustrations":NEWSPAPER_ART}),
        )
    }
}

pub(super) async fn await_comment(
    tx: &mut Tx<'_>,
    t: &Turn,
    args: &Value,
) -> Result<Value, StoreError> {
    let id = uuid(args, "interview")?;
    let exists:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM press_records WHERE universe=$1 AND epoch=$2 AND id=$3 AND kind='Interview' AND data->>'staff'=$4)")
        .bind(t.universe).bind(t.epoch).bind(id).bind(t.staff.to_string()).fetch_one(&mut **tx).await.map_err(db_error)?;
    if !exists || t.purpose == "followup" {
        return Err(StoreError::Conflict);
    }
    enqueue(tx,t.production,t.staff,"followup",&format!("filing:{id}"),
        &format!("Your interview {id} has reached its filing deadline. Read the story and any replies and file what can be established."),t.deadline-1_800_000).await?;
    Ok(json!({"completed":true,"awaiting":id}))
}

pub(super) async fn wake_reporters(
    tx: &mut Tx<'_>,
    production: Uuid,
    u: UniverseId,
    e: Epoch,
    now: i64,
    deadline: i64,
) -> Result<(), StoreError> {
    // A late answer can wake a replacement on the original desk next edition.
    // The cause belongs to the reply across productions; a reply never wakes a
    // fresh turn each day. Taking the production lock serializes this scheduler.
    sqlx::query("INSERT INTO press_turns(production,staff,purpose,cause,assignment,available_at)
       SELECT $1,s.id,'followup','reply:'||r.id::text,'Read reply '||r.id::text||' to interview '||i.id::text||' and its story file. File a sourced follow-up.', $4
       FROM press_records r JOIN press_records i ON i.id=(r.data->>'interview')::uuid AND i.universe=r.universe AND i.epoch=r.epoch AND i.kind='Interview'
       JOIN press_staff original ON original.universe=r.universe AND original.epoch=r.epoch AND original.id::text=i.data->>'staff'
       JOIN press_staff s ON s.universe=r.universe AND s.epoch=r.epoch AND s.desk=original.desk AND s.dismissed_at IS NULL
       WHERE r.universe=$2 AND r.epoch=$3 AND r.kind='Reply' AND r.at_ms<=$4 AND r.at_ms<=$5
         AND NOT EXISTS (SELECT 1 FROM press_turns old JOIN press_production p ON p.id=old.production
           WHERE p.universe=r.universe AND p.epoch=r.epoch AND old.cause='reply:'||r.id::text AND (old.finished OR p.id=$1))
       ORDER BY r.at_ms,r.id LIMIT 12 ON CONFLICT DO NOTHING")
       .bind(production).bind(u.0).bind(e.0).bind(now).bind(deadline).execute(&mut **tx).await.map_err(db_error)?;
    // Once a reply has woken its reporter, the unanswered-interview timer is redundant.
    sqlx::query("UPDATE press_turns timer SET finished=true WHERE timer.production=$1 AND NOT timer.finished
        AND timer.lease_token IS NULL AND timer.cause LIKE 'filing:%' AND EXISTS(
          SELECT 1 FROM press_records r JOIN press_turns wake ON wake.production=$1 AND wake.cause='reply:'||r.id::text
          WHERE r.universe=$2 AND r.epoch=$3 AND r.kind='Reply' AND timer.cause='filing:'||(r.data->>'interview'))")
        .bind(production).bind(u.0).bind(e.0).execute(&mut **tx).await.map_err(db_error)?;
    // Batch late tips by hour. A dispute routes to the diplomacy desk, and
    // both desks see all the same records and attributed handoffs.
    sqlx::query("INSERT INTO press_turns(production,staff,purpose,cause,assignment,available_at)
        SELECT DISTINCT $1,s.id,'followup',r.kind||':'||(r.at_ms/3600000)::text,
          CASE r.kind WHEN 'Dispute' THEN 'Readers dispute a printed clipping. Read the disputes and original clippings, check sources and file a linked correction if warranted.'
                      ELSE 'New tips arrived since the editorial meeting. Check the tip desk, verify the lead, and file news worth printing.' END,$4
        FROM press_records r JOIN press_production p ON p.id=$1 JOIN press_staff s ON s.universe=p.universe AND s.epoch=p.epoch AND s.dismissed_at IS NULL
        AND s.desk=CASE r.kind WHEN 'Dispute' THEN 'diplomacy' ELSE 'community' END
        WHERE r.universe=$2 AND r.epoch=$3 AND r.kind IN ('Tip','Dispute') AND r.at_ms>(SELECT available_at FROM press_turns WHERE production=p.id AND cause='brief') AND r.at_ms<=$4 AND r.at_ms<=$5
        ON CONFLICT DO NOTHING")
        .bind(production).bind(u.0).bind(e.0).bind(now).bind(deadline).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}
