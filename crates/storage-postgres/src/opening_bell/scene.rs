use super::*;
use orbit_engine::world_edit::coordinate_label;
use serde::Deserialize;

#[derive(Deserialize)]
struct Installation {
    stage: String,
    signal_sent: bool,
    taunt_sent: bool,
    docking_sent: bool,
    vigil: BodyId,
    bell: BodyId,
    tern_origin: BodyId,
    port: BodyId,
    port_owner: PlayerId,
    coordinates: Coordinates,
    fleet: Option<FleetId>,
    arrival_at: Option<i64>,
    observed_count: Option<i64>,
}

impl PgStore {
    /// One restartable step per call. Normal game workers settle admitted commands and arrivals.
    pub async fn advance_opening_bell(&self, u: UniverseId, e: Epoch) -> Result<()> {
        let mut tx = self.begin_tx(&self.pool).await?;
        if !enabled(&mut tx, u, e).await? {
            return Ok(());
        }
        let row: Option<Value> = sqlx::query_scalar(
            "SELECT to_jsonb(b) FROM s001_opening_bell b WHERE (universe,epoch)=($1,$2) FOR UPDATE",
        )
        .bind(u.0)
        .bind(e.0)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(row) = row else {
            tx.rollback().await?;
            return self.provision_bell(u, e).await;
        };
        let installation: Installation = serde_json::from_value(row)?;
        let stage = installation.stage.as_str();
        let tern = actor(&mut tx, u, e, "tern").await?;
        let sons = actor(&mut tx, u, e, "recruiter").await?;
        if !installation.signal_sent {
            let signal = format!(
                "Three tones. Vigil [{}]. The Bell, Sensor Phalanx level 10. We heard you from here.",
                coordinate_label(installation.coordinates)
            );
            if self.opening_radio(&mut tx, sons, signal).await? {
                sqlx::query(
                    "UPDATE s001_opening_bell SET signal_sent=true WHERE (universe,epoch)=($1,$2)",
                )
                .bind(u.0)
                .bind(e.0)
                .execute(&mut *tx)
                .await?;
                tx.commit().await?;
                return Ok(());
            }
        }
        if stage == "complete"
            && installation.taunt_sent
            && !installation.docking_sent
            && self
                .opening_radio(&mut tx, tern, "We never sent them our arrival time.".into())
                .await?
        {
            sqlx::query(
                "UPDATE s001_opening_bell SET docking_sent=true WHERE (universe,epoch)=($1,$2)",
            )
            .bind(u.0)
            .bind(e.0)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            return Ok(());
        }
        if matches!(stage, "complete" | "silent") {
            return Ok(());
        }
        let now = crate::ordering::now(&mut tx).await?;
        let next = match stage {
            "signal" => "launch",
            "broadcast" => {
                let eta = installation.arrival_at.ok_or("missing scan deadline")?;
                let count = installation.observed_count.ok_or("missing scan manifest")?;
                if eta <= now {
                    "dock"
                } else {
                    let sent = self
                        .opening_radio(
                            &mut tx,
                            sons,
                            format!(
                                "Tern. {count} Small Cargo{}. You dock at {} UTC.",
                                if count == 1 { "" } else { "s" },
                                utc(eta)?
                            ),
                        )
                        .await?;
                    if !sent {
                        return Ok(());
                    }
                    sqlx::query("UPDATE s001_opening_bell SET taunt_sent=true WHERE (universe,epoch)=($1,$2)").bind(u.0).bind(e.0).execute(&mut *tx).await?;
                    "dock"
                }
            }
            "dock" => {
                let fleet = installation.fleet.ok_or("missing demonstration fleet")?;
                // Read delivery and fleet state at one snapshot. Settlement may
                // commit between two statements at READ COMMITTED.
                let (delivered,outbound):(Option<i64>,bool)=sqlx::query_as("SELECT
                    (SELECT at_ms FROM mission_reports WHERE universe=$1 AND kind='Delivered' AND data->>'fleet'=$2 AND data->'payloads' ? $3),
                    EXISTS(SELECT FROM mission_fleets WHERE universe=$1 AND id=$4 AND data->>'leg'='Outbound')")
                    .bind(u.0).bind(fleet.to_string()).bind(tern.player.to_string()).bind(fleet.0).fetch_one(&mut *tx).await?;
                if let Some(docked) = delivered {
                    if Some(docked) != installation.arrival_at {
                        return Err("delivery disagrees with the paid observation".into());
                    }
                    sqlx::query(
                        "UPDATE s001_opening_bell SET docked_at=$3 WHERE (universe,epoch)=($1,$2)",
                    )
                    .bind(u.0)
                    .bind(e.0)
                    .bind(docked)
                    .execute(&mut *tx)
                    .await?;
                    "complete"
                } else if outbound {
                    return Ok(());
                } else {
                    "silent"
                }
            }
            "launch" | "scan" => {
                tx.commit().await?;
                return self.scene_order(tern, sons, &installation).await;
            }
            _ => return Err("unknown demonstration stage".into()),
        };
        sqlx::query("UPDATE s001_opening_bell SET stage=$3 WHERE (universe,epoch)=($1,$2)")
            .bind(u.0)
            .bind(e.0)
            .bind(next)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
    pub(crate) async fn opening_radio(
        &self,
        tx: &mut Tx<'_>,
        b: Binding,
        text: String,
    ) -> Result<bool> {
        let global: bool =
            sqlx::query_scalar("SELECT global_chat_enabled FROM universes WHERE id=$1 FOR SHARE")
                .bind(b.universe.0)
                .fetch_one(&mut **tx)
                .await?;
        if global {
            let id = crate::opening_worker::command_id(tx).await?;
            self.commit_chat_in(
                tx,
                ChatCommandRequest {
                    context: context(b),
                    command_id: id,
                    action: ChatAction::Send {
                        room: ChatRoom::Global,
                        body: text,
                    },
                },
            )
            .await?;
        }
        Ok(global)
    }
    async fn scene_order(&self, tern: Binding, sons: Binding, s: &Installation) -> Result<()> {
        let launch = s.stage == "launch";
        let order = if launch {
            BellOrder::Launch {
                intent: FleetIntent {
                    origin: s.tern_origin,
                    destination: MissionDestination::Body {
                        id: s.port,
                        expected_kind: BodyKind::Planet,
                        expected_owner: s.port_owner,
                    },
                    ships: vec![ManifestStack {
                        owner: tern.player,
                        ship_type: ShipType::SmallCargo,
                        count: 3,
                    }],
                    mission: Mission::Transport,
                    cargo: Resources {
                        metal: 100 * SCALE,
                        ..Default::default()
                    },
                    speed_percent: 100,
                    attack_group: None,
                    hold_hours: None,
                    keel_defenses: false,
                    cargo_fill: None,
                },
            }
        } else {
            BellOrder::Scan { planet: s.port }
        };
        let u = tern.universe;
        let e = tern.epoch;
        let source = derived_id(InputId(s.vigil.0), &format!("opening-bell:{}", s.stage));
        let receipt = self
            .opening_order(
                u,
                e,
                if launch { "tern" } else { "recruiter" },
                source,
                order,
            )
            .await?;
        let mut tx = self.begin_tx(&self.pool).await?;
        if !enabled(&mut tx, u, e).await? {
            return Ok(());
        }
        let mut report_id = None;
        let mut observation = None;
        let mut fleet = None;
        let next = match receipt.status {
            ReceiptStatus::Pending => return Ok(()),
            ReceiptStatus::Rejected { .. } => "silent",
            ReceiptStatus::Committed { result_ids, .. } => {
                let [id] = result_ids.as_slice() else {
                    return Err("unexpected command result IDs".into());
                };
                let id = Uuid::parse_str(id)?;
                if launch {
                    fleet = Some(id);
                    "scan"
                } else {
                    // The private snapshot is the sole source of both the manifest and the ETA.
                    report_id = Some(id);
                    let report = self.bell_report(&mut tx, sons, ReportId(id)).await?;
                    observation =
                        transport_observation(&report, s.bell, s.port, tern.player, s.tern_origin);
                    // Rows omit fleet IDs. Tie this candidate to the committed
                    // transport before using the report's count and deadline.
                    if let Some((_, eta)) = observation {
                        let matches:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM mission_fleets
                            WHERE universe=$1 AND id=$2 AND owner=$3 AND data->>'leg'='Outbound'
                            AND (data->>'due_at')::bigint=$4 AND (data->>'launched_at')::bigint<=$5)")
                            .bind(u.0).bind(s.fleet.ok_or("missing demonstration fleet")?.0)
                            .bind(tern.player.0).bind(eta).bind(report.at).fetch_one(&mut *tx).await?;
                        if !matches {
                            observation = None;
                        }
                    }
                    if observation.is_some() {
                        "broadcast"
                    } else {
                        "silent"
                    }
                }
            }
        };
        sqlx::query("UPDATE s001_opening_bell SET stage=$4, fleet=coalesce($5,fleet),scan_report=coalesce($6,scan_report),observed_count=$7,arrival_at=$8
            WHERE (universe,epoch,stage)=($1,$2,$3)")
            .bind(u.0).bind(e.0).bind(&s.stage).bind(next).bind(fleet).bind(report_id).bind(observation.map(|t|t.0)).bind(observation.map(|t|t.1)).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
    pub(super) async fn bell_report(
        &self,
        tx: &mut Tx<'_>,
        b: Binding,
        id: ReportId,
    ) -> Result<PhalanxReportV1> {
        let json:Value=sqlx::query_scalar("SELECT r.data->'payloads'->$3->'observation' FROM mission_reports r JOIN mission_report_recipients rr ON rr.report=r.id
            WHERE r.universe=$1 AND r.id=$2 AND rr.recipient=$4 AND r.kind='Phalanx'").bind(b.universe.0).bind(id.0).bind(b.player.to_string()).bind(b.player.0).fetch_one(&mut **tx).await?;
        let PhalanxReport::V1(report) = serde_json::from_value(json)?;
        Ok(report)
    }
}
pub(super) fn utc(at: i64) -> Result<String> {
    Ok(chrono::DateTime::from_timestamp_millis(at)
        .ok_or("invalid UTC deadline")?
        .format("%H:%M:%S")
        .to_string())
}
fn transport_observation(
    r: &PhalanxReportV1,
    bell: BodyId,
    port: BodyId,
    tern: PlayerId,
    origin: BodyId,
) -> Option<(i64, i64)> {
    if r.cost != PHALANX_COST_V1 || r.source.body != Some(bell) || r.target.body != Some(port) {
        return None;
    }
    let mut candidates = r.rows.iter().filter_map(|row| {
        let PhalanxObservationV1::Fleet {
            owner,
            mission: Mission::Transport,
            phase: PhalanxPhase::Outbound,
            endpoints,
            ships,
            deadline: PhalanxDeadline::Arrival(at),
        } = row
        else {
            return None;
        };
        let [
            PhalanxShips {
                ship_type: ShipType::SmallCargo,
                count,
            },
        ] = ships.as_slice()
        else {
            return None;
        };
        (owner.id == tern
            && endpoints.effective_origin.body == Some(origin)
            && endpoints.effective_destination.body == Some(port)
            && *count > 0)
            .then_some((*count, *at))
    });
    let first = candidates.next()?;
    candidates.next().is_none().then_some(first)
}
