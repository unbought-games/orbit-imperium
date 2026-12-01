//! Durable newsroom work. Lease time uses the database clock. Editorial time is
//! passed separately so an explicit local run can advance a disposable universe.
use crate::{PgStore, db_error};
use orbit_application::{Epoch, StoreError, UniverseId};
use serde_json::{Value, json};
use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

mod briefs;
mod copy;
mod evidence;
mod feedback;
mod field_guide;
mod newsroom;
mod publishing;
mod tools;

pub const DAY_MS: i64 = 86_400_000;
pub const NOON_MS: i64 = DAY_MS / 2;
const PREPRESS_MS: i64 = 20 * 60_000;
pub fn edition_noon(now: i64) -> i64 {
    now.div_euclid(DAY_MS) * DAY_MS + NOON_MS
}

#[derive(FromRow)]
pub struct Turn {
    pub id: Uuid,
    pub production: Uuid,
    pub universe: Uuid,
    pub epoch: Uuid,
    pub deadline: i64,
    pub staff: Uuid,
    pub desk: String,
    pub byline: String,
    pub persona: String,
    pub purpose: String,
    pub assignment: String,
    pub brief: Option<String>,
    pub history: Value,
    pub pending: Option<Value>,
    pub token: Uuid,
}

const STAFF: [(&str, &str, &str); 4] = [
    (
        "editor",
        "M. Vell",
        "Editor in chief. Calculating, secretive and exacting. Assign leads, decide what earns the front page, and answer for corrections and personnel.",
    ),
    (
        "salvage",
        "Vera Wake",
        "Salvage correspondent. Measure a battle by who had recyclers in position. Wry, precise and suspicious of a too-tidy explanation.",
    ),
    (
        "community",
        "Pip Bell",
        "Community editor. Read the classifieds, call small empires, and remember the players nobody else notices.",
    ),
    (
        "diplomacy",
        "Cass Vey",
        "Diplomatic affairs. Give rival admirals enough room to contradict their press releases. Protect your sources and ask follow-up questions.",
    ),
];

impl PgStore {
    pub async fn press_schedule(&self, universe: UniverseId, now: i64) -> Result<(), StoreError> {
        self.schedule_press_edition(universe, now, false).await
    }

    pub async fn schedule_press_edition(
        &self,
        universe: UniverseId,
        now: i64,
        rehearsal: bool,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let epoch: Uuid = sqlx::query_scalar("SELECT epoch FROM universes WHERE id=$1 FOR SHARE")
            .bind(universe.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(db_error)?;
        for (desk, byline, persona) in STAFF {
            sqlx::query(
                "INSERT INTO press_staff(universe,epoch,desk,byline,persona,hired_at)
                 VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING",
            )
            .bind(universe.0)
            .bind(epoch)
            .bind(desk)
            .bind(byline)
            .bind(persona)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        }
        let today = edition_noon(now);
        // Preparing tomorrow after today's edition is public gives interviews a
        // full news cycle to receive replies. A cold start can still file today.
        let printed: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM press_production
            WHERE universe=$1 AND epoch=$2 AND deadline=$3 AND published)",
        )
        .bind(universe.0)
        .bind(epoch)
        .bind(today)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?;
        let deadline = if printed { today + DAY_MS } else { today };
        sqlx::query("INSERT INTO press_production(universe,epoch,deadline,rehearsal) VALUES ($1,$2,$3,$4)
            ON CONFLICT (universe,epoch,deadline) DO UPDATE SET rehearsal=true
            WHERE excluded.rehearsal AND NOT press_production.rehearsal AND NOT press_production.published")
            .bind(universe.0).bind(epoch).bind(deadline).bind(rehearsal).execute(&mut *tx).await.map_err(db_error)?;
        let (production,brief,selected):(Uuid,Option<String>,bool)=sqlx::query_as("SELECT id,brief,selection IS NOT NULL FROM press_production WHERE universe=$1 AND epoch=$2 AND deadline=$3 FOR UPDATE")
            .bind(universe.0).bind(epoch).bind(deadline).fetch_one(&mut *tx).await.map_err(db_error)?;
        let editor:Uuid=sqlx::query_scalar("SELECT id FROM press_staff WHERE universe=$1 AND epoch=$2 AND desk='editor' AND dismissed_at IS NULL")
            .bind(universe.0).bind(epoch).fetch_one(&mut *tx).await.map_err(db_error)?;
        // Freeze one FIFO intake at the meeting and another before the first
        // proof. Letters arriving after the proof wait for a subsequent issue.
        if brief.is_none() {
            feedback::schedule(&mut tx, production, editor, now, "feedback:meeting").await?;
        } else if !selected && now >= deadline - PREPRESS_MS {
            let proof_started: bool = sqlx::query_scalar("SELECT EXISTS(SELECT FROM press_turns WHERE production=$1 AND purpose='edit' AND attempts>0)")
                .bind(production).fetch_one(&mut *tx).await.map_err(db_error)?;
            if !proof_started {
                feedback::schedule(&mut tx, production, editor, now, "feedback:proof").await?;
            }
        }
        if brief.is_none() {
            enqueue(&mut tx, production, editor, "brief", "brief", "", now).await?;
        } else if selected {
            enqueue(
                &mut tx, production, editor, "publish", "publish", "", deadline,
            )
            .await?;
        } else {
            newsroom::wake_reporters(&mut tx, production, universe, Epoch(epoch), now, deadline)
                .await?;
            let outstanding:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM press_turns t JOIN press_staff s ON s.id=t.staff
                WHERE t.production=$1 AND t.purpose IN ('report','followup') AND NOT t.finished AND s.dismissed_at IS NULL)")
                .bind(production).fetch_one(&mut *tx).await.map_err(db_error)?;
            if !outstanding {
                enqueue(
                    &mut tx,
                    production,
                    editor,
                    "edit",
                    "edit",
                    "",
                    deadline - PREPRESS_MS,
                )
                .await?;
            }
        }
        tx.commit().await.map_err(db_error)
    }

    pub async fn press_claim(
        &self,
        universe: UniverseId,
        now: i64,
    ) -> Result<Option<Turn>, StoreError> {
        self.press_claim_for(universe, now, None).await
    }
    pub async fn press_claim_for(
        &self,
        universe: UniverseId,
        now: i64,
        only_deadline: Option<i64>,
    ) -> Result<Option<Turn>, StoreError> {
        let token = Uuid::new_v4();
        let id:Option<Uuid>=sqlx::query_scalar("WITH candidate AS (
          SELECT t.id FROM press_turns t JOIN press_production p ON p.id=t.production
          JOIN press_staff s ON s.id=t.staff JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch
          WHERE p.universe=$1 AND p.deadline >= $2 AND ($5::bigint IS NULL OR p.deadline=$5) AND NOT p.published AND NOT t.finished
            AND s.dismissed_at IS NULL AND t.available_at <= $3
            AND (t.lease_until IS NULL OR t.lease_until <= clock_timestamp())
            AND (t.retry_after IS NULL OR t.retry_after <= clock_timestamp() OR t.last_failure='press_turn_step_limit')
            AND (t.purpose='feedback' OR NOT EXISTS(SELECT FROM press_turns f WHERE f.production=p.id AND f.purpose='feedback' AND NOT f.finished))
            AND (t.purpose <> 'edit' OR NOT EXISTS (SELECT 1 FROM press_turns w JOIN press_staff ws ON ws.id=w.staff
              WHERE w.production=p.id AND w.purpose IN ('report','followup') AND NOT w.finished AND ws.dismissed_at IS NULL))
          ORDER BY p.deadline,t.available_at,t.cause FOR UPDATE OF t SKIP LOCKED LIMIT 1)
          UPDATE press_turns t SET lease_token=$4,lease_until=clock_timestamp()+interval '4 minutes',attempts=attempts+1
          FROM candidate WHERE candidate.id=t.id RETURNING t.id")
            .bind(universe.0).bind(edition_noon(now)).bind(now).bind(token).bind(only_deadline)
            .fetch_optional(&self.pool).await.map_err(db_error)?;
        match id {
            Some(_) => self.press_turn(token).await.map(Some),
            None => Ok(None),
        }
    }
    pub async fn press_turn(&self, token: Uuid) -> Result<Turn, StoreError> {
        sqlx::query_as("SELECT t.id,t.production,p.universe,p.epoch,p.deadline,t.staff,s.desk,s.byline,s.persona,
             t.purpose,t.assignment,p.brief,t.history,t.pending,t.lease_token AS token
             FROM press_turns t JOIN press_production p ON p.id=t.production
             JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch
             JOIN press_staff s ON s.id=t.staff WHERE t.lease_token=$1 AND t.lease_until>clock_timestamp()
             AND NOT t.finished AND s.dismissed_at IS NULL")
           .bind(token).fetch_optional(&self.pool).await.map_err(db_error)?.ok_or(StoreError::StaleClaim)
    }
    pub async fn press_checkpoint(
        &self,
        token: Uuid,
        history: &Value,
        pending: Option<&Value>,
        finished: bool,
    ) -> Result<(), StoreError> {
        let updated = sqlx::query(
            "UPDATE press_turns SET history=$2,pending=$3,finished=$4,
            lease_until=CASE WHEN $4 THEN NULL ELSE clock_timestamp()+interval '4 minutes' END,
            lease_token=CASE WHEN $4 THEN NULL ELSE lease_token END
            WHERE lease_token=$1 AND lease_until>clock_timestamp() AND NOT finished",
        )
        .bind(token)
        .bind(history)
        .bind(pending)
        .bind(finished)
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        if updated.rows_affected() != 1 {
            return Err(StoreError::StaleClaim);
        }
        Ok(())
    }
    pub async fn press_release(&self, token: Uuid, reason: &str) -> Result<(), StoreError> {
        sqlx::query("UPDATE press_turns SET lease_token=NULL,lease_until=NULL,last_failure=$2,
           retry_after=clock_timestamp() + CASE WHEN $2='press_turn_step_limit' THEN interval '1 day' ELSE make_interval(secs=>LEAST(300,5*attempts)) END WHERE lease_token=$1")
          .bind(token).bind(reason).execute(&self.pool).await.map_err(db_error)?;
        Ok(())
    }
}

type Tx<'a> = Transaction<'a, Postgres>;
async fn enqueue(
    tx: &mut Tx<'_>,
    production: Uuid,
    staff: Uuid,
    purpose: &str,
    cause: &str,
    assignment: &str,
    at: i64,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO press_turns(production,staff,purpose,cause,assignment,available_at)
        VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING",
    )
    .bind(production)
    .bind(staff)
    .bind(purpose)
    .bind(cause)
    .bind(assignment)
    .bind(at)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}

impl PgStore {
    pub async fn press_development_universe(&self, u: UniverseId) -> Result<bool, StoreError> {
        sqlx::query_scalar("SELECT development FROM universes WHERE id=$1")
            .bind(u.0)
            .fetch_one(&self.pool)
            .await
            .map_err(db_error)
    }
}
pub use tools::permitted;
impl PgStore {
    pub async fn press_printed_today(&self, u: UniverseId, at: i64) -> Result<bool, StoreError> {
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM press_production p JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch
            WHERE p.universe=$1 AND p.deadline=$2 AND p.published)")
            .bind(u.0).bind(edition_noon(at)).fetch_one(&self.pool).await.map_err(db_error)
    }
}

impl PgStore {
    pub async fn press_stalled_at_deadline(
        &self,
        u: UniverseId,
        now: i64,
    ) -> Result<bool, StoreError> {
        let deadline = edition_noon(now);
        if now < deadline {
            return Ok(false);
        }
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM press_turns t JOIN press_production p ON p.id=t.production
            JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch
            WHERE p.universe=$1 AND p.deadline=$2 AND NOT p.published AND NOT t.finished AND t.last_failure IS NOT NULL)")
            .bind(u.0).bind(deadline).fetch_one(&self.pool).await.map_err(db_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn utc_noon_belongs_to_one_calendar_day() {
        assert_eq!(edition_noon(0), NOON_MS);
        assert_eq!(edition_noon(DAY_MS - 1), NOON_MS);
        assert_eq!(edition_noon(DAY_MS), DAY_MS + NOON_MS);
        assert_eq!(edition_noon(-1), -NOON_MS);
    }
}
