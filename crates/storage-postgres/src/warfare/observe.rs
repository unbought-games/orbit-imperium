use super::command::{Force, Opportunity, Target};
use super::*;

impl Post {
    pub(super) async fn yard(self, tx: &mut Tx<'_>) -> Result<Option<Target>> {
        if !sqlx::query_scalar::<_, bool>("SELECT to_regclass('s001_keel_gate') IS NOT NULL")
            .fetch_one(&mut **tx)
            .await?
        {
            return Ok(None);
        }
        let row:Option<(Uuid,Uuid)>=sqlx::query_as("SELECT planet,civilian FROM s001_keel_gate WHERE (universe,epoch)=($1,$2) AND freight_open")
            .bind(self.b.universe.0).bind(self.b.epoch.0).fetch_optional(&mut **tx).await?;
        Ok(row.map(|(planet, owner)| Target(BodyId(planet), PlayerId(owner))))
    }
    async fn paid(
        self,
        tx: &mut Tx<'_>,
        task: &str,
        target: Target,
        scan: PhalanxReportV1,
        yard: Option<Target>,
        inbound: Option<Uuid>,
    ) -> Result<()> {
        if scan.cost != PHALANX_COST_V1
            || scan.source.body != Some(self.bell)
            || scan.target.body != Some(target.0)
        {
            return Err("wrong paid observation".into());
        }
        let (u, e) = (self.b.universe.0, self.b.epoch.0);
        for row in scan.rows {
            let PhalanxObservationV1::Fleet {
                owner,
                mission,
                phase,
                endpoints,
                ships,
                deadline,
            } = row
            else {
                continue;
            };
            let home = endpoints.effective_origin;
            let Some(planet) = home
                .body
                .filter(|_| home.kind == PhalanxEndpointKind::Planet)
            else {
                continue;
            };
            let count = |ship| {
                ships
                    .iter()
                    .filter(|s| s.ship_type == ship)
                    .map(|s| s.count)
                    .sum::<i64>()
            };
            let cargos = count(ShipType::LargeCargo);
            let end = endpoints.effective_destination.body;
            if let (
                Some(yard),
                Mission::Transport,
                PhalanxPhase::Outbound,
                PhalanxDeadline::Arrival(at),
            ) = (yard, mission, phase, &deadline)
                && task == "yard"
                && end == Some(yard.0)
                && target.0 == yard.0
                && cargos > 0
                && *at > scan.at
            {
                sqlx::query("INSERT INTO s001_warfare_inbound VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING")
                  .bind(u).bind(e).bind(yard.0.0).bind(planet.0).bind(owner.id.0).bind(*at).bind(scan.id.0).bind(cargos).execute(&mut **tx).await?;
                continue;
            }
            let (PhalanxPhase::Returning, PhalanxDeadline::Return(eta)) = (phase, deadline) else {
                continue;
            };
            if eta <= self.now || target.0 != planet || target.1 != owner.id {
                continue;
            }
            let strength = match (task, mission) {
                ("sweep", Mission::Harvest) => count(ShipType::Recycler),
                ("sweep", Mission::Transport) => cargos,
                ("home", Mission::Transport) if yard.is_some_and(|y| end == Some(y.0)) => {
                    // Phalanx rows deliberately have no fleet ID. Only match a
                    // homecoming consistent with this specific paid sighting.
                    let observed:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM s001_warfare_inbound WHERE (universe,epoch,report,planet,player,cargos)=($1,$2,$3,$4,$5,$6))")
                        .bind(u).bind(e).bind(inbound).bind(planet.0).bind(owner.id.0).bind(cargos).fetch_one(&mut **tx).await?;
                    if !observed {
                        continue;
                    }
                    cargos
                }
                _ => continue,
            };
            if strength == 0 {
                continue;
            }
            let name = if mission == Mission::Transport {
                "Large Cargo"
            } else {
                "Recycler"
            };
            let escort = ships
                .iter()
                .map(|s| ship_mass(s.ship_type).saturating_mul(s.count))
                .fold(0i64, i64::saturating_add);
            crate::social::lock(tx, self.b).await?;
            let added=sqlx::query("INSERT INTO s001_warfare_leads(universe,epoch,planet,player,observed_at,return_at,ships,report,source,ship,escort_mass)
                SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11 FROM bodies b JOIN s001_opening_bell v ON (v.universe,v.epoch)=($1,$2)
                WHERE (b.universe,b.id,b.owner)=($1,$3,$4) AND b.kind='Planet'
                AND NOT EXISTS(SELECT FROM bot_participation WHERE universe=$1 AND player=$4)
                AND NOT EXISTS(SELECT FROM s001_opening_actors WHERE (universe,epoch,player)=($1,$2,$4))
                AND NOT EXISTS(SELECT FROM alliance_memberships WHERE (universe,epoch,player,alliance)=($1,$2,$4,v.alliance))
                AND NOT EXISTS(SELECT FROM s001_bell_returns WHERE (universe,epoch,planet,return_at)=($1,$2,$3,$6))
                AND EXISTS(SELECT FROM bodies m WHERE m.universe=$1 AND m.id=v.bell AND m.owner=v.recruiter)
                AND s001_warfare_active($1,$2) ON CONFLICT DO NOTHING")
                .bind(u).bind(e).bind(planet.0).bind(owner.id.0).bind(scan.at).bind(eta).bind(strength).bind(scan.id.0)
                .bind(self.key(&format!("lead:{planet}:{eta}"))).bind(name).bind(escort).execute(&mut **tx).await?.rows_affected();
            if added == 1 && !crate::social::blocked(tx, self.b, owner.id).await? {
                let time = chrono::DateTime::from_timestamp_millis(eta)
                    .ok_or("invalid return deadline")?
                    .format("%H:%M:%S");
                let action = SocialAction::Send {
                    player: owner.id,
                    body: format!(
                        "The Bell heard you. {strength} {name} ships due home at [{}] at {time} UTC. Who will be there to meet them?",
                        orbit_engine::world_edit::coordinate_label(home.coordinates)
                    ),
                };
                let id = crate::social::commands::apply(tx, self.b, &action, self.now).await?;
                crate::social::invalidate_social(tx, self.b, &action, id).await?;
            }
        }
        Ok(())
    }
    async fn after_dock(self, tx: &mut Tx<'_>, yard: Target) -> Result<()> {
        // Use the delivery ledger only to confirm a positive unload. Obtain
        // neither return time nor the returning manifest from the fleet table.
        let rows:Vec<(Uuid,Uuid,Uuid,Uuid)>=sqlx::query_as("SELECT i.planet,i.player,i.report,d.fleet FROM s001_warfare_inbound i
          JOIN s001_keel_deliveries d ON (d.universe,d.epoch,d.planet,d.player,d.at_ms)=(i.universe,i.epoch,i.yard,i.player,i.arrival)
          JOIN mission_fleets f ON (f.universe,f.id,f.owner)=(i.universe,d.fleet,d.player)
          WHERE (i.universe,i.epoch,i.yard)=($1,$2,$3) AND i.arrival BETWEEN $4::bigint-600000 AND $4
          AND f.data->'intent'->>'origin'=i.planet::text AND EXISTS(SELECT FROM jsonb_each_text(d.accepted) a WHERE a.value::numeric>0)
          ORDER BY i.cargos DESC,i.arrival,d.fleet LIMIT 1")
          .bind(self.b.universe.0).bind(self.b.epoch.0).bind(yard.0.0).bind(self.now).fetch_all(&mut **tx).await?;
        for (body, player, report, fleet) in rows {
            self.scan(
                tx,
                "home",
                self.key(&format!("dock:{fleet}")),
                Target(BodyId(body), PlayerId(player)),
                Some(report),
            )
            .await?
        }
        Ok(())
    }
}

// Hundredths of a battleship. Freight, probes and static installations
// never qualify as observed military ships. Include station defenses separately.
fn ship_mass(ship: ShipType) -> i64 {
    use ShipType::*;
    match ship {
        LightFighter => 6,
        HeavyFighter => 16,
        Cruiser => 40,
        Battleship => 100,
        Battlecruiser => 200,
        Bomber => 150,
        Destroyer => 200,
        Dreadnought => 30_000,
        SmallCargo | LargeCargo | Recycler | ColonyShip | SolarSatellite | EspionageProbe => 0,
    }
}

fn mass(report: &Value, key: &str) -> i64 {
    report[key]["value"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|unit| {
            let item: ManufacturedItem = serde_json::from_value(unit["item"].clone()).ok()?;
            let count = unit["count"].as_str()?.parse::<i64>().ok()?;
            let weight = match item {
                ManufacturedItem::Ship(ship) => ship_mass(ship),
                ManufacturedItem::Defense(defense) => match defense {
                    DefenseId::RocketLauncher | DefenseId::LightLaser => 6,
                    DefenseId::HeavyLaser | DefenseId::IonCannon => 20,
                    DefenseId::GaussCannon | DefenseId::SmallShieldDome => 70,
                    DefenseId::PlasmaTurret | DefenseId::LargeShieldDome => 250,
                },
                ManufacturedItem::Missile(_) => 0,
            };
            Some(weight.saturating_mul(count))
        })
        .fold(0i64, i64::saturating_add)
}

fn scout_force(report: &Value, dock: bool) -> Option<Force> {
    let small = scout_strength(report)?;
    let ships = mass(report, "fleet");
    let resistance = ships.saturating_add(mass(report, "defenses"));
    let basis = (!dock && ships >= 20_000).then_some(ships / 100);
    Force::choose(small, resistance, basis)
}

fn convoy_force(count: i64, escort: i64, recent_raid: bool, home: &Value) -> Option<Force> {
    let resistance = escort
        .saturating_add(mass(home, "fleet"))
        .saturating_add(mass(home, "defenses"));
    let basis = (count >= 100 && recent_raid).then_some(count.min(300));
    Force::choose((count + 3) / 4, resistance, basis)
}

fn scout_strength(report: &Value) -> Option<i64> {
    let units = |key: &str| {
        report[key]["value"].as_array().map(|v| {
            v.iter()
                .filter_map(|s| s["count"].as_str()?.parse::<i64>().ok())
                .sum::<i64>()
        })
    };
    let ships = units("fleet").unwrap_or(0);
    let guns = units("defenses").unwrap_or(0);
    let stock = report["resources"]["value"]
        .as_object()?
        .values()
        .filter_map(|n| n.as_str()?.parse::<i64>().ok())
        .map(|n| n / SCALE)
        .sum::<i64>();
    if stock < 10_000 && ships < 2 {
        return None;
    }
    Some((stock / 60_000 + ships / 4 + guns / 8).clamp(1, 24))
}
impl PgStore {
    pub(super) async fn observations(
        &self,
        tx: &mut Tx<'_>,
        p: Post,
        yard: Option<Target>,
    ) -> Result<Vec<Opportunity>> {
        let mut choices = vec![];
        let (u, e) = (p.b.universe.0, p.b.epoch.0);
        let rows=sqlx::query("SELECT * FROM s001_warfare_orders WHERE (universe,epoch)=($1,$2) AND NOT processed AND result IS NOT NULL ORDER BY due_at")
            .bind(u).bind(e).fetch_all(&mut **tx).await?;
        for row in rows {
            let result: Uuid = row.try_get("result")?;
            let task: &str = row.try_get("task")?;
            let source: Uuid = row.try_get("source")?;
            let target = Target(
                BodyId(row.try_get("target")?),
                PlayerId(row.try_get("player")?),
            );
            if matches!(task, "probe" | "dock-probe") {
                let report:Option<(Uuid,i64,Value)>=sqlx::query_as("SELECT r.id,r.at_ms,r.data->'payloads'->$3 FROM mission_reports r
                  JOIN mission_report_recipients rr ON rr.report=r.id WHERE r.universe=$1 AND r.kind='Espionage'
                  AND r.data->>'fleet'=$2 AND rr.recipient=$4")
                  .bind(u).bind(result.to_string()).bind(p.b.player.to_string()).bind(p.b.player.0).fetch_optional(&mut **tx).await?;
                if let Some((id, at, detail)) = report {
                    if (0..600_000).contains(&(p.now - at))
                        && detail["target"]["body"] == json!(target.0)
                        && detail["target"]["owner"] == json!(target.1)
                        && (task == "probe" || yard.is_some_and(|y| y.0 == target.0))
                        && let Some(force) = scout_force(&detail, task == "dock-probe")
                    {
                        choices.push(Opportunity {
                            target,
                            force,
                            observed: at,
                            evidence: id,
                            source,
                            eta: None,
                            dock: task == "dock-probe",
                        });
                        continue;
                    }
                } else if p.now - row.try_get::<i64, _>("due_at")? < HOUR {
                    continue;
                }
            } else {
                let scan = self.bell_report(tx, p.b, ReportId(result)).await?;
                p.paid(tx, task, target, scan, yard, row.try_get("evidence")?)
                    .await?;
            }
            sqlx::query("UPDATE s001_warfare_orders SET processed=true WHERE source=$1")
                .bind(source)
                .execute(&mut **tx)
                .await?;
        }
        if let Some(yard) = yard {
            p.after_dock(tx, yard).await?
        }
        let leads=sqlx::query("SELECT * FROM s001_warfare_leads WHERE (universe,epoch)=($1,$2) AND NOT decided AND return_at>$3 ORDER BY ships DESC,return_at LIMIT 1")
            .bind(u).bind(e).bind(p.now).fetch_all(&mut **tx).await?;
        for lead in leads {
            let planet: Uuid = lead.try_get("planet")?;
            let player: Uuid = lead.try_get("player")?;
            let observed: i64 = lead.try_get("observed_at")?;
            // A first station haul predating this chapter still counts. Only
            // faction battle receipts from the week before this scan qualify.
            let recent_raid:bool=sqlx::query_scalar("SELECT EXISTS(
                SELECT FROM s001_salvage_hunts h JOIN mission_reports r ON r.id=h.report
                WHERE (h.universe,h.epoch,h.player)=($1,$2,$3) AND r.at_ms BETWEEN $4 AND $5
                UNION ALL SELECT FROM s001_warfare_service
                WHERE (universe,epoch,player)=($1,$2,$3) AND role='warfare.attack' AND at_ms BETWEEN $4 AND $5)")
                .bind(u).bind(e).bind(player).bind(observed-7*24*HOUR).bind(observed).fetch_one(&mut **tx).await?;
            let known:Option<Value>=sqlx::query_scalar("SELECT r.data->'payloads'->$5 FROM s001_warfare_orders o
                JOIN mission_reports r ON r.universe=o.universe AND r.kind='Espionage' AND r.data->>'fleet'=o.result::text
                JOIN mission_report_recipients rr ON rr.report=r.id AND rr.recipient=$6
                WHERE (o.universe,o.epoch,o.target,o.player)=($1,$2,$3,$4) AND o.task='probe'
                AND r.at_ms BETWEEN $7 AND $8 ORDER BY r.at_ms DESC LIMIT 1")
                .bind(u).bind(e).bind(planet).bind(player).bind(p.b.player.to_string()).bind(p.b.player.0)
                .bind(p.now-600_000).bind(p.now).fetch_optional(&mut **tx).await?;
            if let Some(force) = convoy_force(
                lead.try_get("ships")?,
                lead.try_get("escort_mass")?,
                recent_raid,
                &known.unwrap_or_default(),
            ) {
                choices.insert(
                    0,
                    Opportunity {
                        target: Target(BodyId(planet), PlayerId(player)),
                        force,
                        observed,
                        evidence: lead.try_get("report")?,
                        source: lead.try_get("source")?,
                        eta: Some(lead.try_get("return_at")?),
                        dock: false,
                    },
                );
            } else {
                sqlx::query("UPDATE s001_warfare_leads SET decided=true WHERE source=$1")
                    .bind(lead.try_get::<Uuid, _>("source")?)
                    .execute(&mut **tx)
                    .await?;
            }
        }
        Ok(choices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_convoy_needs_both_a_recent_raid_and_a_large_return() {
        let unknown = Value::Null;
        assert!(!convoy_force(99, 0, true, &unknown).unwrap().heavy);
        assert!(!convoy_force(500, 0, false, &unknown).unwrap().heavy);
        assert_eq!(
            convoy_force(100, 0, true, &unknown),
            Some(Force {
                battleships: 100,
                cruisers: 50,
                heavy: true
            })
        );
        assert!(convoy_force(100, 300 * 100, true, &unknown).is_none());
        let armed = json!({"defenses":{"value":[{"item":{"kind":"Defense","id":"PlasmaTurret"},"count":"200"}]}});
        assert!(convoy_force(500, 0, true, &armed).is_none());
    }

    #[test]
    fn probe_escalation_uses_mobile_combat_strength_not_wealth_or_civilian_hulls() {
        let report = |ship: ShipType, n: i64| json!({"resources":{"value":{"metal":"100000000000000"}},"fleet":{"value":[{"item":ManufacturedItem::Ship(ship),"count":n.to_string()}]}});
        for ship in [
            ShipType::LargeCargo,
            ShipType::Recycler,
            ShipType::SolarSatellite,
            ShipType::EspionageProbe,
        ] {
            assert_eq!(
                scout_force(&report(ship, 1000), false),
                Some(Force {
                    battleships: 24,
                    cruisers: 49,
                    heavy: false
                })
            );
        }
        assert!(scout_force(&report(ShipType::Battleship, 199), false).is_none());
        assert!(scout_force(&report(ShipType::Battleship, 200), true).is_none());
        for (ship, n) in [(ShipType::Battleship, 200), (ShipType::Cruiser, 500)] {
            assert_eq!(
                scout_force(&report(ship, n), false),
                Some(Force {
                    battleships: 250,
                    cruisers: 125,
                    heavy: true
                })
            );
        }
        assert_eq!(
            scout_force(&report(ShipType::Battleship, 250), false),
            Some(Force {
                battleships: 300,
                cruisers: 150,
                heavy: true
            })
        );
        assert!(scout_force(&report(ShipType::Battleship, 300), false).is_none());
    }

    #[test]
    fn strength_uses_disclosed_counts_and_whole_stock() {
        let mut report =
            json!({"resources":{"value":{"metal":"9999999999"}},"fleet":{"visibility":"Unknown"}});
        assert_eq!(scout_strength(&report), None);
        report["fleet"] = json!({"value":[{"count":"2"}]});
        assert_eq!(scout_strength(&report), Some(1));
        report["resources"]["value"]["metal"] = json!("300000000000");
        assert_eq!(scout_strength(&report), Some(5));
        report["fleet"]["value"][0]["count"] = json!("8000");
        assert_eq!(scout_strength(&report), Some(24));
    }
}

#[cfg(test)]
mod seeds;
