use super::*;

pub(super) async fn join(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    f: &MissionFleet,
    old: &WorldRecords,
    new: &WorldRecords,
) -> Result<(), StoreError> {
    let (Some(group), Some(target)) = (f.intent.attack_group, body_target(f)) else {
        return Ok(());
    };
    let (Some(prior), Some(next)) = (old.attack_groups.get(&group), new.attack_groups.get(&group))
    else {
        return Ok(());
    };
    if !next.members.contains(&f.id)
        || prior.members.contains(&f.id)
        || next.arrival_at <= prior.arrival_at
    {
        return Ok(());
    }
    // A player may delay their own group member without being the group leader.
    for original in prior.members.iter().filter_map(|id| old.fleets.get(id)) {
        if original.owner == f.owner
            && original.leg == MissionLeg::Outbound
            && original.intent.mission == Mission::Attack
        {
            observe(
                tx,
                i,
                "intel-delay",
                f.owner,
                original.id.0,
                json!({"join":f.id,"target":target,"group":group,
                "old":prior.arrival_at,"new":next.arrival_at}),
            )
            .await?;
        }
    }
    Ok(())
}

#[derive(serde::Deserialize)]
struct VisibleUnit {
    item: ManufacturedItem,
    #[serde(with = "orbit_engine::decimal_wire")]
    count: i64,
}

pub(super) async fn after_spy(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    state: &GameState,
    f: &MissionFleet,
    report: &MissionReport,
    body: &Body,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    // Probe dispatch, the delaying join, and the original outbound attack each
    // carry independent identities. A later read can never rescue an early probe.
    let delays:Vec<(Uuid,Uuid,i64,i64,i32,i64)>=sqlx::query_as("WITH probe AS (
            DELETE FROM achievement_observations WHERE universe=$1 AND epoch=$2 AND player=$3 AND kind='intel-probe' AND object=$5
            RETURNING *
        ) SELECT delay.object,delay.input,(delay.facts->>'old')::bigint,
               attack.at_ms,attack.phase,attack.sequence
        FROM probe JOIN achievement_observations delay USING(universe,epoch,player)
        JOIN achievement_observations attack USING(universe,epoch,player)
        JOIN mission_fleets flight ON flight.id=delay.object AND flight.universe=delay.universe
        JOIN attack_groups g ON g.universe=delay.universe AND g.id=(delay.facts->>'group')::uuid
        WHERE delay.universe=$1 AND delay.epoch=$2 AND delay.player=$3 AND delay.kind='intel-delay'
        AND delay.facts->>'target'=$4::uuid::text AND probe.kind='intel-probe' AND probe.object=$5
        AND attack.kind='intel-attack' AND attack.object=delay.object
        AND (delay.at_ms,delay.phase,delay.sequence)<(probe.at_ms,probe.phase,probe.sequence)
        AND $6::bigint>(delay.facts->>'old')::bigint AND $6::bigint<(delay.facts->>'new')::bigint
        AND flight.data->>'leg'='Outbound' AND g.data->>'resolved_at' IS NULL AND (g.data->'members') ? flight.id::text
        AND $6::bigint<(g.data->>'arrival_at')::bigint")
        .bind(i.universe.0).bind(i.epoch.0).bind(f.owner.0).bind(body.id.0).bind(f.id.0).bind(i.at)
        .fetch_all(&mut **tx).await.map_err(db_error)?;
    if delays.is_empty() {
        return Ok(());
    }
    let Some(payload) = report.payloads.get(&f.owner) else {
        return Ok(());
    };
    let mut links = Vec::new();
    let visible = if payload["fleet"]["visibility"] == "Known" {
        let units: Vec<VisibleUnit> = serde_json::from_value(payload["fleet"]["value"].clone())
            .map_err(|_| StoreError::CorruptData)?;
        units
            .into_iter()
            .filter_map(|u| match u.item {
                ManufacturedItem::Ship(kind) if u.count > 0 => Some((kind, u.count)),
                _ => None,
            })
            .collect()
    } else {
        BTreeMap::new()
    };
    let mut stationed = BTreeMap::new();
    let mut total = BTreeMap::<ShipType, i128>::new();
    for stack in &state.inventories {
        if stack.body == body.id
            && stack.count > 0
            && let ManufacturedItem::Ship(kind) = stack.item
        {
            stationed.insert((stack.owner, kind), stack.count);
            *total.entry(kind).or_default() += i128::from(stack.count);
        }
    }
    let Some(world) = &state.world else {
        return Ok(());
    };
    for fleet in world
        .records
        .fleets
        .values()
        .filter(|fleet| held_at(fleet, body.id))
    {
        for stack in &fleet.ships {
            *total.entry(stack.ship_type).or_default() += i128::from(stack.count);
        }
    }
    // The report lists aggregate counts. A class proves the arrival only if
    // the visible count exceeds everything the other sources could contribute.
    for (attack, delay, old, at, phase, seq) in delays {
        let evidence = json!({"attack":attack,"delay":delay,"probe":f.id,"report":report.id});
        grants.push(Grant::new(f.owner, "one-last-look", evidence.clone()));
        if visible.is_empty() {
            continue;
        }
        for trace in landings::traces(tx, i, body.id, at, old).await? {
            if trace.order <= (at, phase, seq) || trace.owner == f.owner {
                continue;
            }
            let mut seen = Vec::new();
            for (&kind, &shown) in &visible {
                let cohort = if trace.landed.leg == MissionLeg::Holding {
                    world
                        .records
                        .fleets
                        .get(&trace.landed.fleet)
                        .filter(|v| held_at(v, body.id))
                        .and_then(|v| v.ships.iter().find(|s| s.ship_type == kind))
                        .map_or(0, |s| s.count)
                } else {
                    trace
                        .remaining
                        .get(&kind)
                        .copied()
                        .unwrap_or(0)
                        .min(stationed.get(&(trace.owner, kind)).copied().unwrap_or(0))
                };
                if definitely_reveals(shown, total.get(&kind).copied().unwrap_or(0), cohort) {
                    seen.push(kind);
                }
            }
            if !seen.is_empty() {
                links.push(json!({"attack":attack,"delay":delay,"fleet":trace.landed.fleet,"landed_at":trace.order.0,"seen":seen}));
            }
        }
    }
    if !links.is_empty() {
        observe(
            tx,
            i,
            "intel-ninja",
            f.owner,
            report.id.0,
            json!({"links":links}),
        )
        .await?;
    }
    Ok(())
}

pub(super) async fn acknowledge(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    player: PlayerId,
    report: ReportId,
) -> Result<(), StoreError> {
    let candidate: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT FROM achievement_observations WHERE universe=$1 AND epoch=$2
        AND kind='intel-ninja' AND player=$3 AND object=$4 AND (at_ms,phase,sequence)<($5,$6,$7))",
    )
    .bind(i.universe.0)
    .bind(i.epoch.0)
    .bind(player.0)
    .bind(report.0)
    .bind(i.at)
    .bind(i.phase)
    .bind(i.sequence)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    if candidate {
        observe(tx, i, "intel-read", player, report.0, json!({})).await?;
    }
    Ok(())
}

// Both dedicated detail reads and single-report commands use admission order.
async fn read_links(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    f: &MissionFleet,
) -> Result<Vec<(Uuid, Value)>, StoreError> {
    sqlx::query_as("SELECT DISTINCT n.object,link FROM achievement_observations n
        CROSS JOIN LATERAL jsonb_array_elements(n.facts->'links') link
        WHERE n.universe=$1 AND n.epoch=$2 AND n.player=$3 AND n.kind='intel-ninja' AND n.at_ms>=$4
        AND link->>'attack'=$5::uuid::text
        AND EXISTS (SELECT FROM achievement_observations r WHERE (r.universe,r.epoch,r.player,r.object)=(n.universe,n.epoch,n.player,n.object)
          AND r.kind='intel-read' AND (r.at_ms,r.phase,r.sequence)<($6,$7,$8)
          AND (r.facts->>'source' IS DISTINCT FROM 'detail' OR $7::integer=0 OR r.sequence<$8))")
        .bind(i.universe.0).bind(i.epoch.0).bind(f.owner.0).bind(f.launched_at).bind(f.id.0)
        .bind(i.at).bind(i.phase).bind(i.sequence).fetch_all(&mut **tx).await.map_err(db_error)
}

pub(super) async fn recall(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    f: &MissionFleet,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    for (id, link) in read_links(tx, i, f).await? {
        grants.push(Grant::new(
            f.owner,
            "table-for-one-fewer",
            json!({"report":id,"recall":i.id,"proof":link}),
        ));
    }
    Ok(())
}

pub(super) async fn battle_links(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    f: &MissionFleet,
) -> Result<Vec<(Uuid, Value)>, StoreError> {
    read_links(tx, i, f).await
}

fn definitely_reveals(shown: i64, total: i128, arrived: i64) -> bool {
    arrived > 0
        && total >= i128::from(arrived)
        && i128::from(shown) <= total
        && i128::from(shown) > total - i128::from(arrived)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_counts_the_report_could_not_have_obtained_from_other_sources_prove_a_ninja() {
        // Six newly landed fighters, four already stationed, five from an ally.
        assert!(!definitely_reveals(9, 15, 6));
        assert!(definitely_reveals(10, 15, 6));
        assert!(definitely_reveals(15, 15, 6));
        assert!(!definitely_reveals(15, 15, 0));
    }
}
