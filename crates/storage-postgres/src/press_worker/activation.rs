use super::*;
use orbit_application::newspaper::next_press_time;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Activation {
    epoch: Uuid,
    generation: Uuid,
    first_deadline: i64,
    intake: bool,
    enabled: bool,
    delivery: bool,
    publication: bool,
    art: bool,
    contact_limit: i32,
    controls: Value,
    #[serde(default)]
    uncapped_first: bool,
}

impl PgStore {
    /// Operator-only. Pause and generation changes revoke outstanding leases.
    /// No endpoint or tool exposes this capability to a player or a model.
    pub async fn configure_newsroom(
        &self,
        u: UniverseId,
        input: Value,
        now: i64,
    ) -> Result<(), StoreError> {
        let a: Activation = serde_json::from_value(input).map_err(|_| StoreError::Conflict)?;
        if a.generation.is_nil()
            || !(0..=2).contains(&a.contact_limit)
            || a.first_deadline < NOON_MS
            || a.first_deadline > 253402300799000
            || next_press_time(a.first_deadline - 1) != a.first_deadline
            || (a.delivery && (!a.enabled || !a.intake))
            || (a.enabled
                && [
                    "research",
                    "charter",
                    "editor",
                    "salvage",
                    "community",
                    "diplomacy",
                ]
                .iter()
                .any(|k| a.controls[*k].as_str().is_none_or(|s| s.trim().is_empty())))
        {
            return Err(StoreError::Conflict);
        }
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        sqlx::query("SELECT id FROM universes WHERE id=$1 AND epoch=$2 FOR NO KEY UPDATE")
            .bind(u.0)
            .bind(a.epoch)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?
            .ok_or(StoreError::StaleClaim)?;
        let current:Option<(Uuid,i64)>=sqlx::query_as("SELECT generation,first_deadline FROM press_activation WHERE universe=$1 AND epoch=$2 FOR UPDATE")
            .bind(u.0).bind(a.epoch).fetch_optional(&mut *tx).await.map_err(db_error)?;
        if current != Some((a.generation, a.first_deadline))
            && (a.first_deadline <= now || current.is_some_and(|(g, _)| g == a.generation))
        {
            return Err(StoreError::Conflict);
        }
        sqlx::query("INSERT INTO press_activation(universe,epoch,generation,first_deadline,intake,enabled,delivery,publication,art,contact_limit,controls,uncapped_first)
          VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
          ON CONFLICT(universe,epoch) DO UPDATE SET generation=$3,first_deadline=$4,intake=$5,enabled=$6,delivery=$7,publication=$8,art=$9,contact_limit=$10,controls=$11,uncapped_first=$12,paused=NULL")
          .bind(u.0).bind(a.epoch).bind(a.generation).bind(a.first_deadline).bind(a.intake).bind(a.enabled).bind(a.delivery).bind(a.publication).bind(a.art).bind(a.contact_limit).bind(&a.controls).bind(a.uncapped_first)
          .execute(&mut *tx).await.map_err(db_error)?;
        sqlx::query("UPDATE press_production SET missed=true,superseded=true,close_detail=jsonb_build_object('reason','superseded','generation',$3::uuid)
            WHERE universe=$1 AND epoch=$2 AND NOT published AND NOT missed AND generation IS DISTINCT FROM $3")
            .bind(u.0).bind(a.epoch).bind(a.generation).execute(&mut *tx).await.map_err(db_error)?;
        sqlx::query("UPDATE press_turns t SET lease_token=NULL,lease_until=NULL FROM press_production p
            WHERE t.production=p.id AND p.universe=$1 AND p.epoch=$2 AND (p.superseded OR NOT $3) AND t.lease_token IS NOT NULL")
            .bind(u.0).bind(a.epoch).bind(a.enabled).execute(&mut *tx).await.map_err(db_error)?;
        sqlx::query("UPDATE press_illustrations j SET lease_token=NULL FROM press_editions e WHERE e.id=j.publication AND e.universe=$1 AND e.epoch=$2 AND j.asset_key IS NULL AND (NOT $3 OR e.closes_at<$4)")
            .bind(u.0).bind(a.epoch).bind(a.art).bind(a.first_deadline).execute(&mut *tx).await.map_err(db_error)?;
        if current.is_none() {
            reconcile_ads(&mut tx, u, a.epoch, a.first_deadline).await?;
        }
        tx.commit().await.map_err(db_error)
    }
    pub async fn newsroom_status(&self, u: UniverseId) -> Result<Value, StoreError> {
        sqlx::query_scalar("SELECT jsonb_build_object('epoch',u.epoch,'activation',to_jsonb(a)-'controls',
            'last_printed',(SELECT max(closes_at) FROM press_editions WHERE universe=u.id AND epoch=u.epoch),
            'collisions',(SELECT count(*) FROM press_ad_moves m JOIN press_records r ON r.id=m.source WHERE r.universe=u.id AND r.epoch=u.epoch AND next_deadline IS NULL),
            'latest',(SELECT jsonb_build_object('deadline',p.deadline,'phase',phase,'published',published,'missed',missed,'approved',approval IS NOT NULL AND coalesce(cardinality(selection),0)>0,
            'contacts',(SELECT count(*) FROM press_contact_proposals WHERE production=p.id AND sent_at IS NOT NULL),
            'rounds',(SELECT count(*) FROM press_rounds WHERE production=p.id),
            'estimated_micros',(SELECT coalesce(sum(estimated_micros),0) FROM press_rounds WHERE production=p.id),
            'unpriced',(SELECT count(*) FROM press_rounds WHERE production=p.id AND estimated_micros IS NULL),
            'failed_assignments',(SELECT count(*) FROM press_turns WHERE production=p.id AND failures>=3),
            'uncertain',(SELECT count(*) FROM press_rounds WHERE production=p.id AND outcome IN ('pending','uncertain')))
            FROM press_production p WHERE p.universe=u.id AND p.epoch=u.epoch AND NOT superseded ORDER BY deadline DESC LIMIT 1))
            FROM universes u LEFT JOIN press_activation a ON a.universe=u.id AND a.epoch=u.epoch WHERE u.id=$1")
            .bind(u.0).fetch_one(&self.pool).await.map_err(db_error)
    }
}

async fn reconcile_ads(
    tx: &mut Tx<'_>,
    u: UniverseId,
    epoch: Uuid,
    first: i64,
) -> Result<(), StoreError> {
    let rows:Vec<(Uuid,i64)>=sqlx::query_as("SELECT source,closes_at FROM press_placements WHERE universe=$1 AND epoch=$2
        AND closes_at>coalesce((SELECT max(closes_at) FROM press_editions WHERE universe=$1 AND epoch=$2),0)
        ORDER BY closes_at,source FOR UPDATE")
        .bind(u.0).bind(epoch).fetch_all(&mut **tx).await.map_err(db_error)?;
    for (source, old) in rows {
        let target = next_press_time(old.max(first) - 1);
        if target == old {
            continue;
        }
        let moved=sqlx::query("UPDATE press_placements a SET closes_at=$2 WHERE source=$1 AND NOT EXISTS(
            SELECT FROM press_placements b WHERE b.universe=a.universe AND b.epoch=a.epoch AND b.author=a.author AND b.closes_at=$2)")
            .bind(source).bind(target).execute(&mut **tx).await.map_err(db_error)?.rows_affected()==1;
        sqlx::query("INSERT INTO press_ad_moves VALUES ($1,$2,$3,$4) ON CONFLICT DO NOTHING")
            .bind(source)
            .bind(old)
            .bind(moved.then_some(target))
            .bind(if moved { "calendar" } else { "collision" })
            .execute(&mut **tx)
            .await
            .map_err(db_error)?;
    }
    Ok(())
}
