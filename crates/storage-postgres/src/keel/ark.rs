use super::*;
type Result<T> = std::result::Result<T, WorldEditError>;
pub const LAUNCH: i64 = 1_799_006_400_000;

impl PgStore {
    pub async fn ark_publish(&self, u: UniverseId, e: Epoch) -> Result<Value> {
        let mut tx = self.begin_tx(&self.pool).await?;
        // Serialize publishers, including recovery after an ambiguous commit.
        crate::ordering::gate(&mut tx, u).await?;
        sqlx::query(include_str!("publish.sql"))
            .bind(u.0)
            .bind(e.0)
            .execute(&mut *tx)
            .await
            .map_err(|_| "Ark publication failed. Verify the existing draw before retrying.")?;
        credit_bell(&mut tx, u, e).await?;
        let receipt = verify(&mut tx, u, e).await?;
        tx.commit().await?;
        Ok(receipt)
    }
    pub async fn ark_verify(&self, u: UniverseId, e: Epoch) -> Result<Value> {
        let mut tx = self.begin_tx(&self.pool).await?;
        verify(&mut tx, u, e).await
    }
    pub async fn ark_resolve(&self, u: UniverseId, e: Epoch) -> Result<Value> {
        self.keel_shifts(u, e, LAUNCH).await?;
        let mut tx = self.begin_unlocked(&self.pool).await?;
        crate::pools::world_edit_gate(&mut tx, true).await?;
        if now(&mut tx).await? < LAUNCH {
            return Err("Launch time has not arrived".into());
        }
        verify(&mut tx, u, e).await?;
        sqlx::query(include_str!("resolve.sql"))
            .bind(u.0)
            .bind(e.0)
            .bind(LAUNCH)
            .execute(&mut *tx)
            .await
            .map_err(|_| "Launch settlement failed. Check the committed result.")?;
        let result: Value = sqlx::query_scalar(
            "SELECT outcome FROM s001_ark_result WHERE (universe,epoch)=($1,$2)",
        )
        .bind(u.0)
        .bind(e.0)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or("Check launch clock, pause, pending inputs, shifts and relays before resolving")?;
        tx.commit().await?;
        Ok(result)
    }
}

async fn verify(tx: &mut Tx<'_>, u: UniverseId, e: Epoch) -> Result<Value> {
    Ok(sqlx::query_scalar("SELECT facts||jsonb_build_object('chance',chance,'universe',f.universe,'epoch',f.epoch)
       FROM s001_ark_forecast f JOIN universes u ON (u.id,u.epoch)=(f.universe,f.epoch)
       WHERE (f.universe,f.epoch)=($1,$2)").bind(u.0).bind(e.0)
       .fetch_optional(&mut **tx).await?.ok_or("No verified draw for current site, epoch and bill. Check preview and storage limits. Stop freight if already published.")?)
}

// Scoped arrivals do not necessarily own the universe ordering gate. Lock
// the same installation in both paths, then read evidence in a NEW statement
// so a waiter sees the winner's commit under READ COMMITTED.
pub(crate) async fn credit_bell(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
) -> std::result::Result<(), StoreError> {
    sqlx::query(
        "SELECT bell FROM s001_opening_bell WHERE (universe,epoch)=($1,$2) FOR NO KEY UPDATE",
    )
    .bind(u.0)
    .bind(e.0)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    sqlx::query(include_str!("bell.sql"))
        .bind(u.0)
        .bind(e.0)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(())
}
