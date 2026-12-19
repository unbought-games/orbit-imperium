use super::*;
use yard::{shortage, whole};

pub(super) const SAT: ManufacturedItem = ManufacturedItem::Ship(ShipType::SolarSatellite);

// The order is an upper bound. Other pilots may have delivered freight,
// or the host may already have paid for another batch since volunteering.
fn manifest(s: &GameState, body: &Body, r: &Ruleset, at: i64, limit: i64) -> Result<Resources> {
    if s.research[&body.owner]
        .levels
        .get(&ResearchId::GravitonTechnology)
        .copied()
        .unwrap_or_default()
        > 0
    {
        return Ok(Resources::default());
    }
    let mut b = body.clone();
    b.checkpoint = settle_production(s, body, at, r)?;
    let unit = solar_satellite_unit_energy(&b, r)?;
    if unit == 0 {
        return Ok(Resources::default());
    }
    let queued: i64 = s
        .manufacturing_batches
        .values()
        .filter(|x| x.body == b.id && x.item == SAT)
        .map(|x| x.quantity - x.completed_prefix)
        .sum();
    let deficit = graviton_required_energy(0)? - body_economy(s, &b, r)?.energy.supply;
    let count = ((deficit.max(0) + unit - 1) / unit - queued).min(limit);
    if count <= 0 {
        return Ok(Resources::default());
    }
    Ok(shortage(
        whole(manufacture_terms(&b, SAT, count, r)?.paid()),
        whole(b.checkpoint.amounts),
    ))
}

impl PgStore {
    pub async fn advance_mobilization(&self) -> Result<()> {
        let tasks:Vec<Uuid>=sqlx::query_scalar("SELECT source FROM s001_supply JOIN s001_mobilization USING(universe,epoch)
            JOIN s001_opening o USING(universe,epoch)
            WHERE NOT stopped AND delivered_at IS NULL AND due_at<=s001_opening_now(o.rehearsal_ms)
            AND s001_opening_now(o.rehearsal_ms)<$1 AND s001_opening_beat(universe,epoch)='salvage' ORDER BY due_at")
            .bind(END).fetch_all(self.worker_pool()?).await?;
        for source in tasks {
            Box::pin(self.release_supply(source)).await?;
        }
        Ok(())
    }

    pub(super) async fn release_supply(&self, source: Uuid) -> Result<()> {
        let mut tx = self.begin_unlocked(&self.pool).await?;
        crate::pools::world_edit_gate(&mut tx, true).await?;
        let Some((u,e,account,player,planet,missing,due))=sqlx::query_as::<_,(Uuid,Uuid,Uuid,Uuid,Uuid,i64,i64)>(
            "SELECT universe,epoch,account,player,planet,missing_satellites,due_at FROM s001_supply WHERE source=$1 AND delivered_at IS NULL FOR UPDATE")
            .bind(source).fetch_optional(&mut *tx).await? else{return Ok(())};
        let b = Binding {
            account: AccountId(account),
            player: PlayerId(player),
            universe: UniverseId(u),
            epoch: Epoch(e),
        };
        let Some(c) = crew(&mut tx, b)
            .await?
            .filter(|c| !c.stopped && !c.restricted && (due..END).contains(&c.at))
        else {
            return Ok(());
        };
        let at = ordered_time(&mut tx, b.universe).await?;
        let r = crate::facts::rules(&mut tx, b.universe).await?;
        let s = state(&mut tx, b, &r).await?;
        let Some(body) = s
            .bodies
            .get(&BodyId(planet))
            .filter(|b| b.kind == BodyKind::Planet && b.owner.0 == player)
        else {
            return Ok(());
        };
        let cargo = manifest(&s, body, &r, at, c.kits.min(missing))?;
        if cargo != Resources::default() {
            deliver(&mut tx,b,&r,at,source,json!({"op":"give","planet":world_edit::coordinate_label(body.coordinates),"resources":cargo})).await?;
        }
        sqlx::query(
            "UPDATE s001_supply SET delivered_at=$2,cargo=$3,delivery_sons=$4 WHERE source=$1",
        )
        .bind(source)
        .bind(c.at)
        .bind(json!(cargo))
        .bind(c.sons)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
