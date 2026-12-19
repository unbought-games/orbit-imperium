use super::*;

pub(super) struct Array {
    pub gross: i64,
    pub satellites: i64,
    pub missing: Option<i64>,
    pub queued: i64,
    pub ready: Option<i64>,
    pub batch: Option<Uuid>,
}
pub(super) const GOAL: i64 = 300_000 * SCALE;
fn projection(gross: i64, unit: i64, satellites: i64, mut jobs: Vec<&ManufacturingBatch>) -> Array {
    jobs.sort_by_key(|j| j.queue_sequence);
    let missing = if gross >= GOAL {
        Some(0)
    } else if unit > 0 {
        Some((GOAL - gross + unit - 1) / unit)
    } else {
        None
    };
    let mut queued = 0;
    let mut ready = None;
    let mut batch = None;
    for job in jobs {
        let n = job.quantity - job.completed_prefix;
        if let Some(k) = missing
            && k > queued
            && k <= queued + n
        {
            ready = Some(job.next_due_at + (k - queued - 1) * job.unit_duration_ms);
        }
        queued += n;
        batch = Some(job.id.0);
    }
    Array {
        gross,
        satellites,
        missing,
        queued,
        ready,
        batch,
    }
}
pub(super) async fn read(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    owner: PlayerId,
    planet: BodyId,
    at: i64,
) -> Db<Array> {
    snapshot(tx, u, e, owner).await?.at(planet, at)
}

// All of a captain's planets share one progression read and one validated catalog.
pub(super) struct Snapshot {
    state: GameState,
    rules: Ruleset,
    owner: PlayerId,
}
pub(super) async fn snapshot(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    owner: PlayerId,
) -> Db<Snapshot> {
    let rules = crate::facts::rules(tx, u).await?;
    let s = Box::pin(crate::progression_state::load(
        tx,
        u,
        e,
        &rules,
        Actor::Player(owner),
        &Input::Command(Command::RecallFleet {
            fleet: FleetId::default(),
        }),
        None,
    ))
    .await?;
    Ok(Snapshot {
        state: s,
        rules,
        owner,
    })
}
impl Snapshot {
    pub(super) fn at(&self, planet: BodyId, at: i64) -> Db<Array> {
        let (s, rules, owner) = (&self.state, &self.rules, self.owner);
        let mut body = s
            .bodies
            .get(&planet)
            .filter(|p| p.owner == owner)
            .ok_or(StoreError::NotFound)?
            .clone();
        let bad = |_| StoreError::CorruptData;
        body.checkpoint =
            settle_production(s, &body, at.max(body.checkpoint.at), rules).map_err(bad)?;
        let gross = body_economy(s, &body, rules).map_err(bad)?.energy.supply;
        let unit = solar_satellite_energy(
            &body,
            &s.production_settings
                .get(&planet)
                .ok_or(StoreError::CorruptData)?
                .settings,
            1,
            rules,
        )
        .map_err(StoreError::GameRejected)?;
        let satellites = solar_satellite_count(s, &body, rules).map_err(bad)?;
        Ok(projection(
            gross,
            unit,
            satellites,
            s.manufacturing_batches
                .values()
                .filter(|j| {
                    j.body == planet && j.item == ManufacturedItem::Ship(ShipType::SolarSatellite)
                })
                .collect(),
        ))
    }
}
