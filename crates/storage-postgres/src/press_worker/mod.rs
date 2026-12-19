//! Durable newsroom work. Lease time uses the database clock. Editorial time is
//! passed separately so an explicit local run can advance a disposable universe.
use crate::{PgStore, db_error};
use orbit_application::{Epoch, StoreError, UniverseId};
use serde_json::{Value, json};
use sqlx::{FromRow, Postgres, Transaction};
use uuid::Uuid;

mod activation;
mod copy;
mod edition;
mod evidence;
mod feedback;
mod field_guide;
mod newsroom;
mod publishing;
mod rounds;
mod tools;

pub const DAY_MS: i64 = 86_400_000;
pub const NOON_MS: i64 = DAY_MS / 2;
pub use evidence::newsroom_view;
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
    pub generation: Option<Uuid>,
    pub stage: String,
    pub instructions: Option<String>,
    pub assignment: String,
    pub brief: Option<String>,
    pub history: Value,
    pub pending: Option<Value>,
    pub last_failure: Option<String>,
    pub running_order: Vec<Uuid>,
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
        let staffed: bool = sqlx::query_scalar("SELECT EXISTS(SELECT FROM press_staff WHERE universe=$1 AND epoch=$2 AND desk='editor' AND dismissed_at IS NULL)")
            .bind(universe.0).bind(epoch).fetch_one(&mut *tx).await.map_err(db_error)?;
        if !staffed {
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
        }
        let today = edition_noon(now);
        // Preparing tomorrow after today's edition is public gives interviews a
        // full news cycle to receive replies. A cold start can still file today.
        let printed: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM press_production
            WHERE NOT superseded AND universe=$1 AND epoch=$2 AND deadline=$3 AND (published OR missed))",
        )
        .bind(universe.0)
        .bind(epoch)
        .bind(today)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?;
        let deadline = if printed { today + DAY_MS } else { today };
        sqlx::query("INSERT INTO press_production(universe,epoch,deadline,rehearsal) VALUES ($1,$2,$3,$4)
            ON CONFLICT (universe,epoch,deadline) WHERE NOT superseded DO UPDATE SET rehearsal=true
            WHERE excluded.rehearsal AND NOT press_production.rehearsal AND NOT press_production.published")
            .bind(universe.0).bind(epoch).bind(deadline).bind(rehearsal).execute(&mut *tx).await.map_err(db_error)?;
        let production: Uuid = sqlx::query_scalar("SELECT id FROM press_production WHERE NOT superseded AND universe=$1 AND epoch=$2 AND deadline=$3 FOR UPDATE")
            .bind(universe.0).bind(epoch).bind(deadline).fetch_one(&mut *tx).await.map_err(db_error)?;
        if now < deadline {
            // The press clock and the desks are independent. A reporter can
            // take up their beat even if the editor's first request fails.
            sqlx::query("INSERT INTO press_turns(production,staff,purpose,cause,assignment,available_at)
                SELECT $1,s.id,CASE WHEN desk='editor' THEN 'brief' ELSE 'report' END,
                    CASE WHEN desk='editor' THEN 'brief' ELSE 'desk:'||desk END,
                    CASE WHEN desk='editor' THEN 'Run the edition. Read the desk, commission stories and save the lineup as it develops.'
                         ELSE 'Work your beat. Follow leads, interview and file stories for the editor.' END,$4
                FROM press_staff s WHERE s.universe=$2 AND s.epoch=$3 AND s.dismissed_at IS NULL
                ON CONFLICT DO NOTHING")
                .bind(production).bind(universe.0).bind(epoch).bind(now)
                .execute(&mut *tx).await.map_err(db_error)?;
            newsroom::wake_reporters(&mut tx, production, universe, Epoch(epoch), now, deadline)
                .await?;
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
        self.press_claim_from(universe, now, only_deadline, None)
            .await
    }

    /// Freeze rehearsal membership before contacting a model. A session may
    /// yield or commission another session at the same simulated instant.
    pub async fn press_rehearsal_sessions(
        &self,
        universe: UniverseId,
        deadline: i64,
        now: i64,
    ) -> Result<Vec<Uuid>, StoreError> {
        sqlx::query_scalar(
            "SELECT t.id FROM press_turns t JOIN press_production p ON p.id=t.production
            JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch
            WHERE u.id=$1 AND p.deadline=$2 AND p.deadline>$3 AND NOT p.published AND NOT p.missed
              AND NOT t.finished AND t.purpose<>'publish' AND t.available_at<=$3",
        )
        .bind(universe.0)
        .bind(deadline)
        .bind(now)
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)
    }

    pub async fn press_claim_from(
        &self,
        universe: UniverseId,
        now: i64,
        only_deadline: Option<i64>,
        sessions: Option<&[Uuid]>,
    ) -> Result<Option<Turn>, StoreError> {
        let token = Uuid::new_v4();
        let mut tx = self.worker_pool()?.begin().await.map_err(db_error)?;
        // Lock the staff row as well as the session. The fresh snapshot in the
        // subsequent UPDATE sees any lease which committed while we chose it.
        let candidate: Option<(Uuid,Uuid)> = sqlx::query_as("SELECT t.id,s.id
            FROM press_turns t JOIN press_production p ON p.id=t.production
            JOIN press_staff s ON s.id=t.staff JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch
            WHERE p.universe=$1 AND p.deadline>$2 AND NOT p.superseded
              AND (p.generation IS NULL OR EXISTS(SELECT FROM press_activation a WHERE a.universe=p.universe AND a.epoch=p.epoch AND a.enabled AND a.paused IS NULL AND a.generation=p.generation AND a.first_deadline<=p.deadline))
              AND t.failures<3 AND NOT EXISTS(SELECT FROM press_rounds r WHERE r.turn_id=t.id AND r.outcome IN ('pending','uncertain')) AND ($3::bigint IS NULL OR p.deadline=$3)
              AND ($4::uuid[] IS NULL OR t.id=ANY($4))
              AND NOT p.published AND NOT p.missed AND NOT t.finished AND t.purpose<>'publish'
              AND s.dismissed_at IS NULL AND t.available_at<=$2
              AND (t.retry_after IS NULL OR t.retry_after<=clock_timestamp()
                   OR t.last_failure='press_turn_step_limit')
              AND NOT EXISTS(SELECT FROM press_turns running WHERE running.staff=s.id
                  AND running.lease_until>clock_timestamp() AND NOT running.finished
                  AND EXISTS(SELECT FROM press_production rp WHERE rp.id=running.production AND NOT rp.published AND NOT rp.missed))
            ORDER BY t.last_served_at NULLS FIRST,
                t.available_at,t.cause,t.id
            LIMIT 1 FOR UPDATE OF t,s SKIP LOCKED")
            .bind(universe.0).bind(now).bind(only_deadline).bind(sessions).fetch_optional(&mut *tx).await.map_err(db_error)?;
        let id = if let Some((id, staff)) = candidate {
            sqlx::query_scalar("UPDATE press_turns SET lease_token=$2,lease_until=clock_timestamp()+interval '4 minutes',
                attempts=attempts+1,last_served_at=(extract(epoch FROM clock_timestamp())*1000000)::bigint WHERE id=$1
                AND NOT EXISTS(SELECT FROM press_turns WHERE staff=$3 AND lease_until>clock_timestamp() AND NOT finished
                    AND EXISTS(SELECT FROM press_production p WHERE p.id=press_turns.production AND NOT p.published AND NOT p.missed))
                RETURNING id").bind(id).bind(token).bind(staff)
                .fetch_optional(&mut *tx).await.map_err(db_error)?
        } else {
            None::<Uuid>
        };
        tx.commit().await.map_err(db_error)?;
        match id {
            Some(_) => self.press_turn(token).await.map(Some),
            None => Ok(None),
        }
    }
    pub async fn press_turn(&self, token: Uuid) -> Result<Turn, StoreError> {
        sqlx::query_as("SELECT t.id,t.production,p.universe,p.epoch,p.deadline,t.staff,s.desk,s.byline,s.persona,
             t.purpose,t.stage,p.generation,
             CASE WHEN t.purpose='research' THEN p.controls->>'research'
                  WHEN t.purpose IN ('first_read','hear') THEN ''
                  ELSE concat_ws(E'\n',p.controls->>'charter',p.controls->>s.desk) END instructions,
             t.assignment,p.brief,t.history,t.pending,t.last_failure,coalesce(p.selection,'{}'::uuid[]) AS running_order,t.lease_token AS token
             FROM press_turns t JOIN press_production p ON p.id=t.production
             JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch
             JOIN press_staff s ON s.id=t.staff WHERE t.lease_token=$1 AND t.lease_until>clock_timestamp()
             AND NOT t.finished AND NOT p.published AND NOT p.missed AND s.dismissed_at IS NULL")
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
            "UPDATE press_turns SET history=$2,pending=$3,finished=$4,last_failure=CASE WHEN $4 THEN NULL ELSE last_failure END,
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
    /// A model round is a scheduling quantum, not a limit on the session.
    pub async fn press_yield(&self, token: Uuid, history: &Value) -> Result<(), StoreError> {
        let result=sqlx::query("UPDATE press_turns SET history=$2,pending=NULL,lease_token=NULL,lease_until=NULL,
             retry_after=NULL,last_failure=NULL,failures=0 WHERE lease_token=$1 AND lease_until>clock_timestamp() AND NOT finished")
            .bind(token).bind(history).execute(&self.pool).await.map_err(db_error)?;
        if result.rows_affected() != 1 {
            return Err(StoreError::StaleClaim);
        }
        Ok(())
    }
    pub async fn press_release(&self, token: Uuid, reason: &str) -> Result<(), StoreError> {
        sqlx::query("UPDATE press_turns SET lease_token=NULL,lease_until=NULL,last_failure=$2,failures=failures+1,
           retry_after=clock_timestamp() + make_interval(secs=>LEAST(300::bigint,5::bigint*attempts)::double precision) WHERE lease_token=$1")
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
            WHERE NOT p.superseded AND p.universe=$1 AND p.deadline=$2 AND p.published)")
            .bind(u.0).bind(edition_noon(at)).fetch_one(&self.pool).await.map_err(db_error)
    }
}

impl PgStore {
    pub async fn press_closed_today(&self, u: UniverseId, at: i64) -> Result<bool, StoreError> {
        sqlx::query_scalar("SELECT EXISTS(SELECT FROM press_production p JOIN universes u ON u.id=p.universe AND u.epoch=p.epoch
            WHERE NOT p.superseded AND p.universe=$1 AND p.deadline=$2 AND (p.published OR p.missed))")
            .bind(u.0).bind(edition_noon(at)).fetch_one(&self.pool).await.map_err(db_error)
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
