//! Provider-independent durable dispatch boundary. Never reissue an ambiguous
//! call on lease expiry. Only a known failed request can enter bounded retry.
use super::*;
use crate::press_art::PressArtJob;

#[derive(FromRow)]
struct Gate {
    production: Uuid,
    deadline: i64,
    first_deadline: i64,
    uncapped_first: bool,
    issue_micros: i64,
    period_micros: i64,
    review_micros: i64,
    universe: Uuid,
    epoch: Uuid,
}
impl Gate {
    async fn admit(&self, tx: &mut Tx<'_>, reserve: i64, review: bool) -> Result<(), StoreError> {
        // The initial activation deadline is explicitly unmetered for admission.
        // It still posts usage and counts toward the following period's balance.
        if self.uncapped_first && self.deadline == self.first_deadline {
            return Ok(());
        }
        let (issue,period):(i64,i64)=sqlx::query_as("SELECT coalesce(sum(coalesce(estimated_micros,reserved_micros)) FILTER (WHERE r.production=$1),0)::bigint,
            coalesce(sum(coalesce(estimated_micros,reserved_micros)),0)::bigint FROM press_rounds r JOIN press_production p ON p.id=r.production
            WHERE p.universe=$2 AND p.epoch=$3 AND (p.deadline-$4::bigint)/2592000000=($5::bigint-$4)/2592000000")
            .bind(self.production).bind(self.universe).bind(self.epoch).bind(self.first_deadline).bind(self.deadline).fetch_one(&mut **tx).await.map_err(db_error)?;
        let hold = if review { 0 } else { self.review_micros };
        if issue.saturating_add(reserve).saturating_add(hold) > self.issue_micros
            || period.saturating_add(reserve).saturating_add(hold) > self.period_micros
        {
            return Err(StoreError::PressFiling("press_budget_exhausted".into()));
        }
        Ok(())
    }
}

// Admission and settlement must reprice the entire context at the same boundary.
fn astra_rates(input: i64) -> (i64, i64) {
    if input > 272_000 { (2, 60) } else { (1, 40) }
}

// Reuse the provider's measured token count only for a verbatim extension of
// the same request. Assume no future cache hits. Bound new input by UTF-8
// bytes with room for framing, and price the entire request at its upper tier.
fn reservation(model: &str, request: &Value, previous: Option<(Value, i64)>) -> i64 {
    const FRAMING: i64 = 8192;
    let output = request["max_output_tokens"]
        .as_i64()
        .unwrap_or(16384)
        .max(16384);
    let bytes = || request.to_string().len() as i64;
    if model != "gpt-6.3-astra" {
        // Preserve the existing conservative allowance for unpriced models.
        return ((bytes() + FRAMING) * 40).saturating_add(output.saturating_mul(60));
    }
    let measured = previous.and_then(|(prior, tokens)| {
        let prefix = prior["input"].as_array()?;
        let current = request["input"].as_array()?;
        if tokens <= 0
            || prefix.is_empty()
            || !current.starts_with(prefix)
            || prior["tools"] != request["tools"]
            || prior["model"] != model
            || request["model"] != model
        {
            return None;
        }
        let suffix = serde_json::to_vec(&current[prefix.len()..]).ok()?;
        tokens.checked_add(suffix.len() as i64)
    });
    let input = measured.unwrap_or_else(bytes).saturating_add(FRAMING);
    let (tier, output_rate) = astra_rates(input);
    input
        .saturating_mul(10 * tier)
        .saturating_add(output.saturating_mul(output_rate))
}

impl PgStore {
    pub async fn reserve_round(
        &self,
        t: &Turn,
        model: &str,
        request: &Value,
    ) -> Result<Uuid, StoreError> {
        // Read only the latest settled request for this turn before locking
        // the shared budget. The lease and all spend are checked under lock.
        let previous = if t.history[0]["provider_requests"].as_u64().unwrap_or(0) > 0 {
            sqlx::query_as(
                "SELECT checkpoint->'request',(usage->>'input_tokens')::bigint
                FROM press_rounds WHERE turn_id=$1 AND model=$2 AND outcome='complete'
                  AND estimated_micros IS NOT NULL AND checkpoint ? 'request'
                ORDER BY started_at DESC LIMIT 1",
            )
            .bind(t.id)
            .bind(model)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_error)?
        } else {
            None
        };
        let reserve = reservation(model, request, previous);
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let gate:Gate=sqlx::query_as("SELECT p.id production,p.deadline,a.* FROM press_activation a
           JOIN universes u ON a.universe=u.id AND a.epoch=u.epoch
           JOIN press_production p ON (p.universe,p.epoch,p.generation)=(a.universe,a.epoch,a.generation)
           JOIN press_turns t ON t.production=p.id WHERE t.id=$1 AND t.lease_token=$2 AND t.lease_until>clock_timestamp()
           AND NOT t.finished AND NOT (p.rehearsal OR p.superseded OR p.published OR p.missed)
           AND a.paused IS NULL AND a.enabled AND p.deadline>=a.first_deadline
           AND p.deadline>floor(extract(epoch FROM clock_timestamp())*1000)::bigint FOR UPDATE OF a,t")
            .bind(t.id).bind(t.token).fetch_optional(&mut *tx).await.map_err(db_error)?.ok_or(StoreError::StaleClaim)?;
        gate.admit(
            &mut tx,
            reserve,
            matches!(t.purpose.as_str(), "proof" | "first_read" | "revise"),
        )
        .await?;
        let id=sqlx::query_scalar("INSERT INTO press_rounds(production,turn_id,role,stage,provider,model,effort,checkpoint,reserved_micros)
            SELECT t.production,t.id,s.desk,t.stage,'responses-v1',$2,'high',jsonb_build_object('assignment',t.assignment,'request',$3::jsonb,
                'notebook',s.notebook,'release',r.id,'version',r.version,'purpose',t.purpose,'history',$4::jsonb),$5
            FROM press_turns t JOIN press_staff s ON s.id=t.staff JOIN press_evidence_releases r ON r.production=t.production WHERE t.id=$1 RETURNING id")
            .bind(t.id).bind(model).bind(request).bind(&t.history).bind(reserve).fetch_one(&mut *tx).await.map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        Ok(id)
    }
    pub async fn reserve_art(
        &self,
        job: &PressArtJob,
        model: &str,
        stage: &str,
    ) -> Result<Uuid, StoreError> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let gate:Gate=sqlx::query_as("SELECT p.id production,p.deadline,a.* FROM press_activation a
           JOIN universes u ON a.universe=u.id AND a.epoch=u.epoch
           JOIN press_production p ON (p.universe,p.epoch,p.generation)=(a.universe,a.epoch,a.generation)
           JOIN press_editions e ON (p.universe,p.epoch,p.deadline)=(e.universe,e.epoch,e.closes_at)
           JOIN press_illustrations j ON j.publication=e.id WHERE j.clipping=$1 AND j.lease_token=$2 AND j.available_at>now()
           AND a.paused IS NULL AND a.art AND p.published AND NOT p.rehearsal AND p.deadline>=a.first_deadline
           AND NOT EXISTS(SELECT FROM press_rounds r WHERE r.clipping=j.clipping AND r.outcome IN ('pending','uncertain')) FOR UPDATE OF a,j")
            .bind(job.clipping).bind(job.token).fetch_optional(&mut *tx).await.map_err(db_error)?.ok_or(StoreError::StaleClaim)?;
        let reserve = if stage == "illustration" {
            4_000_000_i64
        } else {
            3_000_000
        };
        gate.admit(&mut tx, reserve, true).await?;
        let id=sqlx::query_scalar("INSERT INTO press_rounds(production,clipping,role,stage,provider,model,effort,checkpoint,reserved_micros)
            VALUES($1,$2,'art',$3,'openai',$4,$5,'{}',$6) RETURNING id")
            .bind(gate.production).bind(job.clipping).bind(stage).bind(model).bind(if stage=="illustration"{"medium"}else{"high"}).bind(reserve)
            .fetch_one(&mut *tx).await.map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        Ok(id)
    }

    pub async fn renew_round(&self, token: Uuid) -> Result<(), StoreError> {
        let alive=sqlx::query("UPDATE press_turns t SET lease_until=clock_timestamp()+interval '4 minutes' FROM press_production p JOIN press_activation a
             ON (p.universe,p.epoch,p.generation)=(a.universe,a.epoch,a.generation)
             WHERE t.production=p.id AND t.lease_token=$1 AND t.lease_until>clock_timestamp() AND NOT t.finished AND a.enabled AND a.paused IS NULL
             AND p.deadline>floor(extract(epoch FROM clock_timestamp())*1000)::bigint AND NOT p.missed AND NOT p.published")
             .bind(token).execute(&self.pool).await.map_err(db_error)?;
        if alive.rows_affected() != 1 {
            return Err(StoreError::StaleClaim);
        }
        Ok(())
    }

    pub async fn settle_round(&self, id: Uuid, result: &Value) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let (model,production):(String,Uuid)=sqlx::query_as("SELECT model,production FROM press_rounds WHERE id=$1 AND outcome='pending' FOR UPDATE")
            .bind(id).fetch_optional(&mut *tx).await.map_err(db_error)?.ok_or(StoreError::StaleClaim)?;
        let outcome = result["outcome"].as_str().ok_or(StoreError::Conflict)?;
        let estimate = estimate(&model, &result["usage"]);
        sqlx::query("UPDATE press_rounds SET outcome=$2,usage=$3,output=$4,request_id=$5,estimated_micros=$6 WHERE id=$1")
            .bind(id).bind(outcome).bind(&result["usage"]).bind(&result["output"]).bind(result["request_id"].as_str()).bind(estimate)
            .execute(&mut *tx).await.map_err(db_error)?;
        if matches!(outcome, "credentials" | "quota" | "rejected") {
            sqlx::query("UPDATE press_activation a SET paused=$2 FROM press_production p WHERE p.id=$1 AND (p.universe,p.epoch,p.generation)=(a.universe,a.epoch,a.generation)")
                .bind(production).bind(outcome).execute(&mut *tx).await.map_err(db_error)?;
        }
        // Save the normalized result and continuation atomically with the bill.
        // No model effect is executed here. The next claimant replays receipts.
        if outcome == "complete" && result["history"].is_array() {
            sqlx::query("UPDATE press_turns t SET history=$2,pending=$3 FROM press_rounds r WHERE r.id=$1 AND r.turn_id=t.id AND NOT t.finished AND t.failures<3")
                .bind(id).bind(&result["history"]).bind(&result["output"]).execute(&mut *tx).await.map_err(db_error)?;
        }
        tx.commit().await.map_err(db_error)
    }
}

// Standard tier microdollars. Unknown price or missing usage stays reserved.
fn estimate(model: &str, usage: &Value) -> Option<i64> {
    let input = usage["input_tokens"].as_i64()?.clamp(0, 10_000_000);
    let output = usage["output_tokens"].as_i64()?.clamp(0, 10_000_000);
    let details = &usage["input_tokens_details"];
    let hits = details["cached_tokens"]
        .as_i64()
        .unwrap_or_default()
        .clamp(0, input);
    if model == "gpt-image-2.6-flare" {
        return Some((input - hits) * 8 + hits * 2 + output * 30);
    }
    if model != "gpt-6.3-astra" {
        return None;
    }
    let writes = details["cache_write_tokens"]
        .as_i64()
        .unwrap_or_default()
        .clamp(0, input - hits);
    let (tier, output_rate) = astra_rates(input);
    Some(
        ((input - hits - writes) * 8 + writes * 10) * tier
            + (hits * 4 * tier + 9) / 10
            + output * output_rate,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_growing_transcript_reserves_measured_prefix_plus_uncached_new_input() {
        let model = "gpt-6.3-astra";
        let prior = json!({"model":model,"tools":[],"input":["a".repeat(450_000)]});
        let mut next = prior.clone();
        next["input"].as_array_mut().unwrap().push(json!("x"));
        // 125,346 measured tokens, five new bytes, 8,192 framing and 16,384 output.
        assert_eq!(
            reservation(model, &next, Some((prior.clone(), 125_346))),
            1_990_790
        );
        assert!(reservation(model, &next, Some((prior.clone(), 270_000))) > 6_500_000);
        let fresh = reservation(model, &next, None);
        assert!(fresh > 10_000_000);
        let mut changed = prior.clone();
        changed["tools"] = json!(["extra"]);
        assert_eq!(reservation(model, &next, Some((changed, 125_346))), fresh);
        next["input"][0] = json!("b".repeat(450_000));
        assert_eq!(reservation(model, &next, Some((prior, 125_346))), fresh);
    }

    #[test]
    fn long_context_reprices_every_token_including_cache_hits() {
        let mut usage = json!({"input_tokens":272000,"output_tokens":100,"input_tokens_details":{"cached_tokens":10000,"cache_write_tokens":2000}});
        assert_eq!(estimate("gpt-6.3-astra", &usage), Some(2_108_000));
        usage["input_tokens"] = json!(272001);
        assert_eq!(estimate("gpt-6.3-astra", &usage), Some(4_214_016));
        assert_eq!(estimate("unknown", &usage), None);
    }
}
