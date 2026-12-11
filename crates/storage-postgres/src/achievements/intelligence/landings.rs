use super::*;
use crate::achievements::battles::roster::{Origin, origins};
use serde::Deserialize;

type Ships = BTreeMap<ShipType, i64>;

#[derive(Deserialize)]
pub(super) struct Landing {
    pub fleet: FleetId,
    pub mission: Mission,
    pub leg: MissionLeg,
    ships: Ships,
}

pub(super) struct Trace {
    pub owner: PlayerId,
    pub landed: Landing,
    pub order: (i64, i32, i64),
    pub(super) remaining: Ships,
}

impl Trace {
    // With interchangeable docked hulls, a later departure may have taken
    // any ship of its class. Credit only hulls that definitely remained.
    fn debit(&mut self, spent: &Ships) {
        for (kind, n) in spent {
            if let Some(remaining) = self.remaining.get_mut(kind) {
                *remaining = remaining.saturating_sub(*n).max(0);
            }
        }
    }

    pub fn participates(
        &self,
        stationed: &Ships,
        held: Option<&MissionFleet>,
        body: BodyId,
    ) -> bool {
        if self.landed.leg == MissionLeg::Holding {
            return held.is_some_and(|f| held_at(f, body) && !f.ships.is_empty());
        }
        self.remaining
            .iter()
            .any(|(kind, n)| *n > 0 && stationed.get(kind).is_some_and(|qty| qty >= n))
    }

    fn wiped(&self, started: &Ships, survivors: &Ships) -> bool {
        if self.landed.leg == MissionLeg::Holding {
            return *started == self.landed.ships
                && !started.is_empty()
                && survivors.values().all(|n| *n == 0);
        }
        !self.landed.ships.is_empty()
            && self.landed.ships.iter().all(|(kind, n)| {
                self.remaining.get(kind) == Some(n)
                    && started.get(kind).is_some_and(|total| total >= n)
                    && survivors.get(kind).copied().unwrap_or(0) == 0
            })
    }
}

pub(super) async fn arrival(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    old: &MissionFleet,
    f: &MissionFleet,
) -> Result<(), StoreError> {
    let body = match (old.leg, f.leg) {
        (MissionLeg::Returning, MissionLeg::Returned) => Some(f.intent.origin),
        (MissionLeg::Outbound, MissionLeg::Deployed | MissionLeg::Holding) => body_target(f),
        _ => None,
    };
    if let Some(body) = body {
        let ships: Ships = f
            .ships
            .iter()
            .filter(|s| s.owner == f.owner && s.count > 0)
            .map(|s| (s.ship_type, s.count))
            .collect();
        if !ships.is_empty() {
            // A qualifying attacker must already be flying when these ships land.
            // Ordinary unthreatened traffic needs no private manifest history.
            sqlx::query("INSERT INTO achievement_observations(universe,epoch,input,kind,player,object,at_ms,phase,sequence,facts)
                SELECT $1,$2,$3,'intel-landing',$4,$5,$6,$7,$8,$9 WHERE EXISTS(
                    SELECT FROM mission_fleets WHERE universe=$1 AND data->>'leg'='Outbound'
                      AND data->'intent'->'destination'->>'id'=$5::uuid::text AND data->'intent'->>'mission'='Attack')
                ON CONFLICT DO NOTHING").bind(i.universe.0).bind(i.epoch.0).bind(i.id.0).bind(f.owner.0).bind(body.0)
                .bind(i.at).bind(i.phase).bind(i.sequence).bind(json!({"fleet":f.id,"mission":f.intent.mission,"leg":f.leg,"ships":ships}))
                .execute(&mut **tx).await.map_err(db_error)?;
        }
    }
    Ok(())
}

pub(super) async fn withdrawals(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    c: &ChangeSet,
) -> Result<(), StoreError> {
    let mut spent: BTreeMap<(PlayerId, BodyId), Ships> = BTreeMap::new();
    for inv in &c.inventories {
        if let ManufacturedItem::Ship(kind) = inv.item
            && let Some(prev) = s
                .inventories
                .iter()
                .find(|p| p.owner == inv.owner && p.body == inv.body && p.item == inv.item)
            && prev.count > inv.count
        {
            spent
                .entry((inv.owner, inv.body))
                .or_default()
                .insert(kind, prev.count - inv.count);
        }
    }
    for ((player, body), ships) in spent {
        // Debits matter only while a real inbound attack could still fight
        // previously landed ships. Older ACS delays remain eligible until impact.
        sqlx::query("INSERT INTO achievement_observations(universe,epoch,input,kind,player,object,at_ms,phase,sequence,facts)
            SELECT $1,$2,$3,'intel-debit',$4,$5,$6,$7,$8,$9 WHERE EXISTS(
                SELECT FROM mission_fleets f WHERE f.universe=$1 AND f.data->>'leg'='Outbound'
                  AND f.data->'intent'->'destination'->>'id'=$5::uuid::text AND f.data->'intent'->>'mission'='Attack'
                  AND EXISTS(SELECT FROM achievement_observations l WHERE l.universe=$1 AND l.epoch=$2 AND l.object=$5
                    AND l.player=$4 AND l.kind='intel-landing' AND l.at_ms>=(f.data->>'launched_at')::bigint))
            ON CONFLICT DO NOTHING").bind(i.universe.0).bind(i.epoch.0).bind(i.id.0).bind(player.0).bind(body.0)
            .bind(i.at).bind(i.phase).bind(i.sequence).bind(json!({"ships":ships})).execute(&mut **tx).await.map_err(db_error)?;
    }
    Ok(())
}

pub(super) async fn traces(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    target: BodyId,
    from: i64,
    through: i64,
) -> Result<Vec<Trace>, StoreError> {
    type Row = (String, Uuid, i64, i32, i64, Value);
    let rows:Vec<Row>=sqlx::query_as("SELECT kind,player,at_ms,phase,sequence,facts FROM achievement_observations
        WHERE universe=$1 AND epoch=$2 AND object=$3 AND kind IN ('intel-landing','intel-debit')
        AND at_ms BETWEEN $4 AND $5 AND (at_ms,phase,sequence)<($5,$6,$7) ORDER BY at_ms,phase,sequence,kind")
        .bind(i.universe.0).bind(i.epoch.0).bind(target.0).bind(from).bind(i.at).bind(i.phase).bind(i.sequence)
        .fetch_all(&mut **tx).await.map_err(db_error)?;
    let mut candidates = Vec::<Trace>::new();
    for (kind, who, at, phase, seq, data) in rows {
        if kind == "intel-landing" && at <= through {
            let landed: Landing =
                serde_json::from_value(data).map_err(|_| StoreError::CorruptData)?;
            candidates.push(Trace {
                owner: PlayerId(who),
                order: (at, phase, seq),
                remaining: landed.ships.clone(),
                landed,
            });
        } else if kind == "intel-debit" {
            let spent: Ships = serde_json::from_value(data["ships"].clone())
                .map_err(|_| StoreError::CorruptData)?;
            for trace in candidates
                .iter_mut()
                .filter(|t| t.owner.0 == who && t.landed.leg != MissionLeg::Holding)
            {
                trace.debit(&spent);
            }
        }
    }
    Ok(candidates)
}

impl Origin {
    fn ships(&self) -> Ships {
        self.units
            .iter()
            .filter_map(|u| match u.item {
                ManufacturedItem::Ship(k) if u.count > 0 => Some((k, u.count)),
                _ => None,
            })
            .collect()
    }
}

pub(super) async fn combat(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    lead: &MissionFleet,
    report: &MissionReport,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    let Some(body) = body_target(lead).and_then(|id| s.bodies.get(&id)) else {
        return Ok(());
    };
    let Some(payload) = report.payloads.values().find(|v| v["kind"] == "Combat") else {
        return Ok(());
    };
    let participants = origins(&payload["participants"]).ok_or(StoreError::CorruptData)?;
    let survivors = origins(&payload["survivors"]).ok_or(StoreError::CorruptData)?;
    let Some(world) = &s.world else { return Ok(()) };
    let attack: Vec<_> = participants
        .iter()
        .filter(|p| p.side == BattleSide::Attacker)
        .filter_map(|p| match p.origin {
            BattleOrigin::Fleet(id) => world
                .records
                .fleets
                .get(&id)
                .filter(|f| f.intent.mission == Mission::Attack),
            _ => None,
        })
        .collect();
    if attack.is_empty() {
        return Ok(());
    }
    let military: i128 = participants
        .iter()
        .filter(|p| p.side == BattleSide::Attacker)
        .flat_map(|p| p.ships())
        .filter(|(k, _)| super::super::is_military(*k))
        .map(|(_, n)| i128::from(n))
        .sum();
    let mut start = i.at.saturating_sub(60_000);
    let mut fight_links = BTreeMap::new();
    for f in &attack {
        if body.kind == BodyKind::Planet {
            let seen: Option<Uuid> = sqlx::query_scalar(
                "SELECT last_input FROM achievement_spy_contacts
                WHERE universe=$1 AND epoch=$2 AND player=$3 AND body=$4
                AND last_at >= $5 AND (last_at,last_phase,last_sequence)<($6,$7,$8)",
            )
            .bind(i.universe.0)
            .bind(i.epoch.0)
            .bind(f.owner.0)
            .bind(body.id.0)
            .bind(i.at.saturating_sub(3_600_000))
            .bind(i.at)
            .bind(i.phase)
            .bind(i.sequence)
            .fetch_optional(&mut **tx)
            .await
            .map_err(db_error)?;
            // Look Before You Leap uses a full hour independently of the ninja window.
            if let Some(scan) = seen {
                grants.push(Grant::new(
                    f.owner,
                    "look-before-you-leap",
                    json!({"spy_input":scan,"battle":report.id}),
                ));
            }
        }
        // Original ACS arrivals may precede the delayed battle by more than a minute.
        if survivors
            .iter()
            .all(|p| p.origin != BattleOrigin::Fleet(f.id) || p.ships().is_empty())
        {
            let links = acs::battle_links(tx, i, f).await?;
            for (_, link) in &links {
                if let Some(since) = link["landed_at"].as_i64() {
                    start = start.min(since);
                }
            }
            fight_links.insert(f.id, links);
        }
    }
    let candidates = traces(tx, i, body.id, start, i.at).await?;
    for trace in candidates {
        let origin = if trace.landed.leg == MissionLeg::Holding {
            BattleOrigin::Fleet(trace.landed.fleet)
        } else {
            BattleOrigin::Stationed(body.id)
        };
        let Some(row) = participants.iter().find(|p| {
            p.origin == origin && p.owner == trace.owner && p.side == BattleSide::Defender
        }) else {
            continue;
        };
        let started = row.ships();
        if !trace.participates(
            &started,
            world.records.fleets.get(&trace.landed.fleet),
            body.id,
        ) {
            continue;
        }
        let remaining = survivors
            .iter()
            .find(|p| p.origin == origin && p.owner == trace.owner)
            .map(Origin::ships)
            .unwrap_or_default();
        let wiped = trace.wiped(&started, &remaining);
        let elapsed = i.at - trace.order.0;
        for f in &attack {
            if let Some(links) = fight_links.get(&f.id) {
                for (spy, link) in links
                    .iter()
                    .filter(|(_, link)| link["fleet"] == json!(trace.landed.fleet))
                {
                    let visible: Vec<ShipType> = serde_json::from_value(link["seen"].clone())
                        .map_err(|_| StoreError::CorruptData)?;
                    if !visible.iter().any(|k| {
                        started.get(k).is_some_and(|n| *n > 0)
                            && (trace.landed.leg == MissionLeg::Holding
                                || trace.remaining.get(k).is_some_and(|n| *n > 0))
                    }) {
                        continue;
                    }
                    grants.push(Grant::new(
                        f.owner,
                        "i-read-the-report",
                        json!({"report":spy,"battle":report.id,"proof":link}),
                    ));
                }
            }
            if elapsed > 60_000 {
                continue;
            }
            let seen:Vec<(Value,String)>=sqlx::query_as("SELECT scan.facts->'report',scan.facts->>'phase'
                FROM achievement_observations scan JOIN achievement_observations launch USING(universe,epoch,player)
                WHERE scan.universe=$1 AND scan.epoch=$2 AND scan.player=$3 AND scan.object=$4 AND scan.kind='intel-scan'
                AND launch.kind='intel-attack' AND launch.object=$5 AND launch.facts->>'target'=$6::uuid::text
                AND (scan.at_ms,scan.phase,scan.sequence)<(launch.at_ms,launch.phase,launch.sequence)
                AND (launch.at_ms,launch.phase,launch.sequence)<($7,$8,$9)
                ORDER BY scan.at_ms DESC").bind(i.universe.0).bind(i.epoch.0).bind(f.owner.0).bind(trace.landed.fleet.0)
                .bind(f.id.0).bind(body.id.0).bind(trace.order.0).bind(trace.order.1).bind(trace.order.2)
                .fetch_all(&mut **tx).await.map_err(db_error)?;
            for (scan, phase) in seen {
                let ev = json!({"scan":scan,"fleet":trace.landed.fleet,"attack":f.id,"battle":report.id});
                grants.push(Grant::new(f.owner, "beat-the-unloading-crew", ev.clone()));
                if wiped && elapsed <= 1000 {
                    grants.push(Grant::new(f.owner, "right-on-the-tick", ev.clone()));
                }
                if wiped
                    && phase == "Returning"
                    && trace.landed.leg == MissionLeg::Returned
                    && matches!(
                        trace.landed.mission,
                        Mission::Attack | Mission::Transport | Mission::Harvest
                    )
                {
                    grants.push(Grant::new(trace.owner, "wish-i-hadnt-checked", ev));
                }
            }
        }
        if trace.owner == body.owner
            && payload["outcome"] == "DefenderVictory"
            && military >= 100
            && elapsed <= 60_000
        {
            let attacks: Vec<_> = attack.iter().map(|f| f.id.0).collect();
            let incoming: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT FROM achievement_observations
                WHERE universe=$1 AND epoch=$2 AND kind='intel-attack' AND object=ANY($3)
                AND (at_ms,phase,sequence)<($4,$5,$6))",
            )
            .bind(i.universe.0)
            .bind(i.epoch.0)
            .bind(&attacks)
            .bind(trace.order.0)
            .bind(trace.order.1)
            .bind(trace.order.2)
            .fetch_one(&mut **tx)
            .await
            .map_err(db_error)?;
            if incoming {
                grants.push(Grant::new(
                    trace.owner,
                    "beat-you-home",
                    json!({"fleet":trace.landed.fleet,"battle":report.id}),
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn landing_proof_accounts_for_departed_hulls_and_separate_defenders() {
        let ships = Ships::from([(ShipType::LightFighter, 5), (ShipType::Cruiser, 2)]);
        let mut trace = Trace {
            owner: PlayerId(Uuid::nil()),
            order: (10, 1, 1),
            remaining: ships.clone(),
            landed: Landing {
                fleet: FleetId(Uuid::nil()),
                mission: Mission::Deploy,
                leg: MissionLeg::Deployed,
                ships,
            },
        };
        let started = Ships::from([
            (ShipType::LightFighter, 9),
            (ShipType::Cruiser, 2),
            (ShipType::Bomber, 8),
        ]);
        let other_survivors = Ships::from([(ShipType::Bomber, 4)]);
        let body = BodyId(Uuid::nil());
        assert!(trace.participates(&started, None, body));
        assert!(trace.wiped(&started, &other_survivors));
        assert!(!trace.wiped(&started, &Ships::from([(ShipType::LightFighter, 1)])));
        trace.debit(&Ships::from([(ShipType::LightFighter, 5)]));
        assert!(trace.participates(&started, None, body));
        assert!(!trace.wiped(&started, &other_survivors));
        trace.debit(&Ships::from([(ShipType::Cruiser, 2)]));
        assert!(!trace.participates(&started, None, body));
    }
}
