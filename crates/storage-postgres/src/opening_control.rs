use crate::{PgStore, db_error, enrollment::EnrollmentKind, opening, ordering::Tx};
use orbit_application::*;
use serde_json::{Value, json};
use uuid::Uuid;

const ANDROMEDA: Uuid = Uuid::from_u128(0xd0cc49155e594b1ba223df1e2048ef18);

pub(crate) async fn scope(tx: &mut Tx<'_>, u: Uuid, e: Uuid) -> Result<bool, StoreError> {
    let development: bool =
        sqlx::query_scalar("SELECT development FROM universes WHERE id=$1 AND epoch=$2 FOR SHARE")
            .bind(u)
            .bind(e)
            .fetch_optional(&mut **tx)
            .await
            .map_err(db_error)?
            .ok_or(StoreError::EpochChanged)?;
    if u != ANDROMEDA && !development {
        return Err(StoreError::Conflict);
    }
    Ok(development && u != ANDROMEDA)
}

impl PgStore {
    pub async fn opening_inspect(&self, u: Uuid) -> Result<Value, StoreError> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let e: Uuid = sqlx::query_scalar("SELECT epoch FROM universes WHERE id=$1 FOR SHARE")
            .bind(u)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?
            .ok_or(StoreError::NotFound)?;
        scope(&mut tx, u, e).await?;
        let status = opening::status(&mut tx, u, e).await?;
        let schedule: Option<Value> = sqlx::query_scalar(
            "SELECT to_jsonb(o)-'universe'-'epoch' FROM s001_opening o WHERE (universe,epoch)=($1,$2)",
        )
        .bind(u)
        .bind(e)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?;
        let radio: Option<Uuid> = sqlx::query_scalar(
            "SELECT radio_command FROM s001_opening_discoveries WHERE (universe,epoch)=($1,$2)",
        )
        .bind(u)
        .bind(e)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?
        .flatten();
        let actors: Value = sqlx::query_scalar(
            "SELECT coalesce(jsonb_object_agg(role,player),'{}'::jsonb) FROM s001_opening_actors WHERE (universe,epoch)=($1,$2)",
        )
        .bind(u)
        .bind(e)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?;
        Ok(
            json!({"universe":u,"epoch":e,"status":status,"schedule":schedule,"actors":actors,"radio_command":radio}),
        )
    }

    pub async fn opening_tern(&self, u: Uuid, e: Uuid) -> Result<(), StoreError> {
        let mut tx = self.begin_tx(&self.pool).await?;
        scope(&mut tx, u, e).await?;
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT FROM s001_opening_actors WHERE (universe,epoch,role)=($1,$2,'tern'))",
        )
        .bind(u)
        .bind(e)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        if !exists {
            self.enroll_inner(
                Registration {
                    recruitment: None,
                    name: "Tern".into(),
                    password_hash: "!campaign".into(),
                    policy: SignupPolicy {
                        universe: UniverseId(u),
                        max_players: u32::MAX,
                    },
                    digest: String::new(),
                    csrf: String::new(),
                    previous: None,
                },
                None,
                EnrollmentKind::Tern,
                Some(Epoch(e)),
                None,
            )
            .await?;
        }
        Ok(())
    }

    pub async fn opening_schedule(
        &self,
        u: Uuid,
        e: Uuid,
        beat: &str,
        at: i64,
        dawn: Option<i64>,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin_tx(&self.pool).await?;
        scope(&mut tx, u, e).await?;
        let sql = match (beat, dawn) {
            ("signal", Some(d)) if at >= 0 && d > at => "INSERT INTO s001_opening(universe,epoch,signal_ms,dawn_ms)
                SELECT $1,$2,$3,$4 FROM s001_opening_actors WHERE (universe,epoch,role)=($1,$2,'tern')
                ON CONFLICT(universe,epoch) DO UPDATE SET signal_ms=EXCLUDED.signal_ms
                WHERE (s001_opening.signal_ms,s001_opening.dawn_ms)=(EXCLUDED.signal_ms,EXCLUDED.dawn_ms)",
            ("vigil", None) => "UPDATE s001_opening SET vigil_ms=$3 WHERE (universe,epoch)=($1,$2)
                AND $4::bigint IS NULL AND $3>=signal_ms AND (vigil_ms IS NULL OR vigil_ms=$3)",
            ("salvage", None) => "UPDATE s001_opening SET salvage_ms=$3 WHERE (universe,epoch)=($1,$2)
                AND $4::bigint IS NULL AND $3>=vigil_ms AND (salvage_ms IS NULL OR salvage_ms=$3)",
            _ => return Err(StoreError::Conflict),
        };
        let count = sqlx::query(sql)
            .bind(u)
            .bind(e)
            .bind(at)
            .bind(dawn)
            .execute(&mut *tx)
            .await
            .map_err(db_error)?
            .rows_affected();
        if count != 1 {
            return Err(StoreError::Conflict);
        }
        tx.commit().await.map_err(db_error)
    }

    pub async fn opening_rehearse(&self, u: Uuid, e: Uuid, at: i64) -> Result<(), StoreError> {
        let mut tx = self.begin_tx(&self.pool).await?;
        if !scope(&mut tx, u, e).await? || at < 0 {
            return Err(StoreError::Conflict);
        }
        let count= sqlx::query(
            "UPDATE s001_opening SET rehearsal_ms=$3 WHERE (universe,epoch)=($1,$2) AND (rehearsal_ms IS NULL OR rehearsal_ms<=$3)",
        )
        .bind(u)
        .bind(e)
        .bind(at)
        .execute(&mut *tx)
        .await
        .map_err(db_error)?.rows_affected();
        if count != 1 {
            return Err(StoreError::Conflict);
        }
        tx.commit().await.map_err(db_error)
    }

    pub async fn opening_key(
        &self,
        u: Uuid,
        e: Uuid,
        role: &str,
        digest: Option<&str>,
    ) -> Result<(), StoreError> {
        if digest.is_some_and(|d| {
            d.len() != 64
                || !d
                    .bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        }) {
            return Err(StoreError::Conflict);
        }
        let mut tx = self.begin_tx(&self.pool).await?;
        scope(&mut tx, u, e).await?;
        let count= sqlx::query(
            "UPDATE s001_opening_actors SET inbox_key_digest=$4 WHERE (universe,epoch,role)=($1,$2,$3)",
        )
        .bind(u)
        .bind(e)
        .bind(role)
        .bind(digest)
        .execute(&mut *tx)
        .await
        .map_err(db_error)?.rows_affected();
        if count != 1 {
            return Err(StoreError::NotFound);
        }
        tx.commit().await.map_err(db_error)
    }
}
