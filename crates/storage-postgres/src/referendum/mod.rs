//! Ballot choices never enter chat, ordinary correspondence or a public ledger.
//! Lock the election BEFORE sampling the clock. After waiting for a competing
//! transaction, a new READ COMMITTED statement sees its ballot and the new time.
use crate::{PgStore, binding, db_error, ordering::Tx};
use orbit_application::*;
use orbit_engine::*;
use serde_json::{Value, json};
use uuid::Uuid;

mod dispatch;
mod release;

const DAY: i64 = 86_400_000;
const CARGOS: i64 = 10;
const CRUISERS: i64 = 4;
type Result<T> = std::result::Result<T, WorldEditError>;

struct Election {
    at: i64,
    close: i64,
    stopped: bool,
    shares: i64,
    council: i64,
    independent: i64,
    freight: i64,
    escorts: i64,
    delivered: i64,
}

impl Election {
    fn end(&self) -> i64 {
        self.close + DAY
    }
    fn phase(&self) -> &'static str {
        if self.at < self.close {
            "mandate"
        } else if self.council <= self.independent {
            "claim"
        } else if self.at < self.end() {
            "resolution"
        } else {
            "release"
        }
    }
    fn allocation(&self) -> &'static str {
        if self.escorts > self.freight {
            "escorts"
        } else {
            "freight"
        }
    }
    fn totals(&self) -> Value {
        let urgent = match self.phase() {
            "mandate" => self.close - self.at <= DAY / 4,
            "resolution" => self.end() - self.at <= DAY / 4,
            _ => false,
        };
        json!({"urgent":urgent,"phase":self.phase(),"stopped":self.stopped,"close":self.close,"end":self.end(),
            "shares":self.shares,"cargos":CARGOS,"cruisers":CRUISERS,
            "council":self.council,"independent":self.independent,"freight":self.freight,
            "escorts":self.escorts,"delivered":self.delivered})
    }
}

async fn enroll(tx: &mut Tx<'_>, u: Uuid, e: Uuid) -> Result<()> {
    sqlx::query(
        "INSERT INTO s001_shares SELECT universe,epoch,account,player FROM s001_captains
        WHERE (universe,epoch)=($1,$2) AND NOT EXISTS (
            SELECT FROM s001_shares s WHERE (s.universe,s.epoch,s.account)=($1,$2,s001_captains.account)
        ) ON CONFLICT DO NOTHING",
    )
    .bind(u)
    .bind(e)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn election(tx: &mut Tx<'_>, u: Uuid, e: Uuid, register: bool) -> Result<Option<Election>> {
    let Some((start, stopped)) = sqlx::query_as::<_, (i64, bool)>(
        "SELECT start_ms,stopped FROM s001_referendum WHERE (universe,epoch)=($1,$2) AND NOT withheld FOR UPDATE",
    )
    .bind(u)
    .bind(e)
    .fetch_optional(&mut **tx)
    .await?
    else {
        return Ok(None);
    };
    let at: Option<i64> = sqlx::query_scalar(
        "SELECT s001_opening_now(rehearsal_ms) FROM s001_opening
        WHERE (universe,epoch)=($1,$2) AND s001_opening_beat($1,$2)='salvage'
        AND EXISTS(SELECT FROM s001_salvage WHERE (universe,epoch)=($1,$2))",
    )
    .bind(u)
    .bind(e)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(at) = at.filter(|at| *at >= start) else {
        return Ok(None);
    };
    let close = start + 3 * DAY;
    if register && !stopped && at < close {
        enroll(tx, u, e).await?;
    }
    let (shares, council, independent, freight, escorts, delivered) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM s001_shares WHERE (universe,epoch)=($1,$2)),
         count(*) FILTER(WHERE choice='council'), count(*) FILTER(WHERE choice='independent'),
         count(*) FILTER(WHERE role='resolution' AND choice='freight'),
         count(*) FILTER(WHERE role='resolution' AND choice='escorts'),
         count(*) FILTER(WHERE role='delivery')
         FROM s001_reserve_events WHERE (universe,epoch)=($1,$2)",
    )
    .bind(u)
    .bind(e)
    .fetch_one(&mut **tx)
    .await?;
    Ok(Some(Election {
        at,
        close,
        stopped,
        shares,
        council,
        independent,
        freight,
        escorts,
        delivered,
    }))
}

pub(crate) async fn view(
    tx: &mut Tx<'_>,
    b: Binding,
) -> std::result::Result<Option<Value>, StoreError> {
    let (u, e) = (b.universe.0, b.epoch.0);
    let Some(v) = election(tx, u, e, false)
        .await
        .map_err(|_| StoreError::CorruptData)?
    else {
        return Ok(None);
    };
    let mut totals = v.totals();
    totals["mine"] = sqlx::query_scalar::<_, Value>(
        "SELECT jsonb_build_object('mandate',max(choice) FILTER(WHERE role='mandate'),
            'resolution',max(choice) FILTER(WHERE role='resolution'),
            'claim',max(choice) FILTER(WHERE role='claim'),
            'delivered',max(choice) FILTER(WHERE role='delivery'),
            'planet',max(planet::text),'coordinates',max(coordinates))
         FROM s001_captains c JOIN s001_shares USING(universe,epoch,account,player)
         LEFT JOIN s001_reserve_events USING(universe,epoch,account,player)
         WHERE (universe,epoch,account,player)=($1,$2,$3,$4) GROUP BY account",
    )
    .bind(u)
    .bind(e)
    .bind(b.account.0)
    .bind(b.player.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?
    .unwrap_or(Value::Null);
    Ok(Some(totals))
}

pub(crate) async fn cast(
    tx: &mut Tx<'_>,
    b: Binding,
    round: ReserveRound,
    choice: ReserveChoice,
) -> std::result::Result<(), StoreError> {
    use ReserveChoice::*;
    use ReserveRound::*;
    let role = match round {
        Mandate => "mandate",
        Resolution => "resolution",
        Claim => "claim",
    };
    let choice = match (round, choice) {
        (Mandate, Council) => "council",
        (Mandate, Independent) => "independent",
        (Claim | Resolution, Freight) => "freight",
        (Claim | Resolution, Escorts) => "escorts",
        _ => return Err(StoreError::Conflict),
    };
    let (u, e) = (b.universe.0, b.epoch.0);
    binding::require_gameplay(tx, b.universe, b.player).await?;
    let v = election(tx, u, e, true)
        .await
        .map_err(|_| StoreError::CorruptData)?
        .ok_or(StoreError::Conflict)?;
    if v.stopped {
        return Err(StoreError::Conflict);
    }
    let prior:Option<String>=sqlx::query_scalar(
        "SELECT choice FROM s001_reserve_events WHERE (universe,epoch,account,player,role)=($1,$2,$3,$4,$5)")
        .bind(u).bind(e).bind(b.account.0).bind(b.player.0).bind(role).fetch_optional(&mut **tx).await.map_err(db_error)?;
    if let Some(old) = prior {
        return (old == choice).then_some(()).ok_or(StoreError::Conflict);
    }
    if v.phase() != role {
        return Err(StoreError::Conflict);
    }
    let inserted=sqlx::query("INSERT INTO s001_reserve_events(universe,epoch,account,player,role,choice,at_ms,sons)
        SELECT universe,epoch,account,player,$5,$6,$7,sons FROM s001_shares JOIN s001_captains USING(universe,epoch,account,player)
        WHERE (universe,epoch,account,player)=($1,$2,$3,$4)")
        .bind(u).bind(e).bind(b.account.0).bind(b.player.0).bind(role).bind(choice).bind(v.at)
        .execute(&mut **tx).await.map_err(db_error)?;
    (inserted.rows_affected() == 1)
        .then_some(())
        .ok_or(StoreError::Conflict)
}

impl PgStore {
    pub async fn referendum_control(
        &self,
        u: Uuid,
        e: Uuid,
        verb: &str,
        start: Option<i64>,
    ) -> Result<Value> {
        let mut tx = self.begin_tx(&self.pool).await?;
        crate::opening_control::scope(&mut tx, u, e).await?;
        match (verb, start) {
            ("schedule", Some(ms)) => {
                let created=sqlx::query("INSERT INTO s001_referendum(universe,epoch,start_ms)
                    SELECT o.universe,o.epoch,$3 FROM s001_opening o JOIN s001_salvage USING(universe,epoch)
                    JOIN s001_opening_bell USING(universe,epoch)
                    WHERE (o.universe,o.epoch)=($1,$2) AND o.salvage_ms<=$3
                    AND (SELECT count(*) FROM s001_opening_actors WHERE (universe,epoch)=($1,$2) AND role IN ('tern','recruiter'))=2
                    ON CONFLICT(universe,epoch) DO UPDATE SET start_ms=excluded.start_ms
                    WHERE s001_referendum.start_ms=excluded.start_ms")
                    .bind(u).bind(e).bind(ms).execute(&mut *tx).await?;
                if created.rows_affected() != 1 {
                    return Err("missing salvage, actors or incompatible schedule".into());
                }
                if sqlx::query_scalar::<_,bool>("SELECT s001_opening_now(rehearsal_ms)<$3 FROM s001_opening WHERE (universe,epoch)=($1,$2)").bind(u).bind(e).bind(ms+3*DAY).fetch_one(&mut *tx).await? {
                    enroll(&mut tx,u,e).await?;
                }
            }
            ("stop" | "resume", None) => {
                if sqlx::query(
                    "UPDATE s001_referendum r SET stopped=$3,
                       withheld=$3 AND (r.withheld OR s001_opening_now(o.rehearsal_ms)<r.start_ms)
                     FROM s001_opening o WHERE (r.universe,r.epoch)=($1,$2) AND (o.universe,o.epoch)=($1,$2)",
                )
                .bind(u)
                .bind(e)
                .bind(verb == "stop")
                .execute(&mut *tx)
                .await?
                .rows_affected()
                    != 1
                {
                    return Err("no schedule".into());
                }
            }
            ("status", None) => {}
            _ => return Err("invalid referendum command".into()),
        }
        let status:Value=sqlx::query_scalar("SELECT jsonb_build_object('universe',$1::uuid,'epoch',$2::uuid,
            'schedule',(SELECT to_jsonb(r) FROM s001_referendum r WHERE (universe,epoch)=($1,$2)),
            'sent',(SELECT jsonb_object_agg(scene,n) FROM (SELECT scene,count(*) n FROM s001_referendum_dispatches
            WHERE (universe,epoch)=($1,$2) AND NOT blocked GROUP BY scene) t))").bind(u).bind(e).fetch_one(&mut *tx).await?;
        let mut status = status;
        status["public"] = election(&mut tx, u, e, false)
            .await?
            .map_or(Value::Null, |v| v.totals());
        tx.commit().await?;
        Ok(status)
    }
}
