//! An operator nominates a planet to scan. Only positive, paid, recipient-visible
//! observations can produce a warning and a normally quoted flight.
use super::*;
use scene::utc;

impl PgStore {
    pub async fn opening_scan_returns(
        &self,
        u: UniverseId,
        e: Epoch,
        planet: BodyId,
        source: Uuid,
    ) -> Result<Value> {
        let mut tx = self.begin_tx(&self.pool).await?;
        if !enabled(&mut tx, u, e).await? {
            return Err("Vigil has not opened for this epoch".into());
        }
        let saved:Uuid=sqlx::query_scalar("INSERT INTO s001_bell_watches(universe,epoch,source,planet) VALUES($1,$2,$3,$4)
            ON CONFLICT(universe,epoch,source) DO UPDATE SET source=EXCLUDED.source RETURNING planet")
            .bind(u.0).bind(e.0).bind(source).bind(planet.0).fetch_one(&mut *tx).await?;
        if saved != planet.0 {
            return Err("scan source already belongs to another planet".into());
        }
        tx.commit().await?;
        let receipt = self
            .opening_order(u, e, "recruiter", source, BellOrder::Scan { planet })
            .await?;
        let ReceiptStatus::Committed { result_ids, .. } = &receipt.status else {
            if matches!(receipt.status, ReceiptStatus::Rejected { .. }) {
                sqlx::query("UPDATE s001_bell_watches SET done=true WHERE (universe,epoch,source)=($1,$2,$3)").bind(u.0).bind(e.0).bind(source).execute(&self.pool).await?;
            }
            return Ok(json!({"scan":receipt}));
        };
        let [id] = result_ids.as_slice() else {
            return Err("invalid scan receipt".into());
        };
        let report_id = ReportId(id.parse()?);
        let mut tx = self.begin_tx(&self.pool).await?;
        let sons = actor(&mut tx, u, e, "recruiter").await?;
        authorize_order(&mut tx, sons, "recruiter").await?;
        let scan = self.bell_report(&mut tx, sons, report_id).await?;
        let bell: Uuid =
            sqlx::query_scalar("SELECT bell FROM s001_opening_bell WHERE (universe,epoch)=($1,$2)")
                .bind(u.0)
                .bind(e.0)
                .fetch_one(&mut *tx)
                .await?;
        if scan.cost != PHALANX_COST_V1
            || scan.source.body != Some(BodyId(bell))
            || scan.target.body != Some(planet)
        {
            return Err("unexpected scan source or target".into());
        }
        let at = crate::ordering::now(&mut tx).await?;
        crate::social::lock(&mut tx, sons).await?;
        for row in scan.rows {
            let PhalanxObservationV1::Fleet {
                mission: Mission::Harvest,
                phase: PhalanxPhase::Returning,
                owner,
                ships,
                endpoints,
                deadline: PhalanxDeadline::Return(eta),
            } = row
            else {
                continue;
            };
            if eta <= at
                || endpoints.effective_origin.body != Some(planet)
                || !ships
                    .iter()
                    .any(|s| s.ship_type == ShipType::Recycler && s.count > 0)
            {
                continue;
            }
            let source = Uuid::new_v4();
            let new=sqlx::query("INSERT INTO s001_bell_returns(universe,epoch,player,planet,return_at,report,launch_source,state)
                SELECT $1,$2,$3,$4,$5,$6,$7,'observed' FROM bodies b WHERE (b.universe,b.owner,b.id)=($1,$3,$4)
                AND NOT EXISTS(SELECT FROM bot_participation WHERE (universe,player)=($1,$3))
                AND NOT EXISTS(SELECT FROM s001_opening_actors WHERE (universe,epoch,player)=($1,$2,$3))
                AND NOT EXISTS(SELECT FROM s001_warfare_leads WHERE (universe,epoch,player,planet,return_at)=($1,$2,$3,$4,$5))
                ON CONFLICT DO NOTHING")
                .bind(u.0).bind(e.0).bind(owner.id.0).bind(planet.0).bind(eta).bind(report_id.0).bind(source).execute(&mut *tx).await?.rows_affected();
            if new == 1 && !crate::social::blocked(&mut tx, sons, owner.id).await? {
                let id = crate::opening_worker::command_id(&mut tx).await?;
                self.commit_social_in(
                    &mut tx,
                    SocialCommandRequest {
                        context: context(sons),
                        command_id: id,
                        action: SocialAction::Send {
                            player: owner.id,
                            body: format!(
                                "Your recyclers return to [{}] at {} UTC. The Bell heard you.",
                                orbit_engine::world_edit::coordinate_label(scan.target.coordinates),
                                utc(eta)?
                            ),
                        },
                    },
                )
                .await?;
                sqlx::query("UPDATE s001_bell_returns SET warning=$2 WHERE launch_source=$1")
                    .bind(source)
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        sqlx::query(
            "UPDATE s001_bell_watches SET done=true WHERE (universe,epoch,source)=($1,$2,$3)",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(source)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(json!({"scan":receipt}))
    }
    #[cfg(feature = "test-support")]
    pub async fn pending_bell_returns(&self) -> Result<Vec<Uuid>> {
        // Use the game clock again when deciding whether the flight can arrive in time.
        Ok(sqlx::query_scalar("SELECT launch_source FROM s001_bell_returns WHERE state IN ('waiting','observed') AND s001_opening_beat(universe,epoch) IN ('vigil','salvage') ORDER BY return_at")
            .fetch_all(&self.pool).await?)
    }
    pub async fn advance_bell_return(&self, source: Uuid) -> Result<()> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let row=sqlx::query("SELECT r.*,b.vigil,EXISTS(SELECT FROM bodies moon WHERE moon.universe=r.universe AND moon.id=b.bell) AS moon_alive
            FROM s001_bell_returns r JOIN s001_opening_bell b USING(universe,epoch)
            WHERE r.launch_source=$1 AND r.state IN ('waiting','observed')").bind(source).fetch_optional(&mut *tx).await?;
        let Some(row) = row else {
            return Ok(());
        };
        let u = UniverseId(row.try_get("universe")?);
        let e = Epoch(row.try_get("epoch")?);
        if !enabled(&mut tx, u, e).await? {
            return Ok(());
        }
        let sons = actor(&mut tx, u, e, "recruiter").await?;
        let now = crate::ordering::now(&mut tx).await?;
        let target_time: i64 = row.try_get("return_at")?;
        let launch_at: Option<i64> = row.try_get("launch_at")?;
        let already_ordered: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT FROM s001_bell_orders WHERE (universe,epoch,source)=($1,$2,$3))",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(source)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        let intent = FleetIntent {
            origin: BodyId(row.try_get("vigil")?),
            destination: MissionDestination::Body {
                id: BodyId(row.try_get("planet")?),
                expected_kind: BodyKind::Planet,
                expected_owner: PlayerId(row.try_get("player")?),
            },
            mission: Mission::Attack,
            ships: vec![ManifestStack {
                owner: sons.player,
                ship_type: ShipType::Cruiser,
                count: 3,
            }],
            cargo: Resources::default(),
            speed_percent: 100,
            attack_group: None,
            keel_defenses: false,
            cargo_fill: None,
            hold_hours: None,
        };
        let mut due = launch_at;
        let mut fleet = None;
        let state = if already_ordered {
            self.settle_return_order(sons, source, intent, &mut fleet)
                .await?
        } else if !row.try_get::<bool, _>("moon_alive")? || now >= target_time {
            "passed"
        } else if launch_at.is_some_and(|at| now < at) {
            return Ok(());
        } else {
            let quote = self.opening_quote(sons, &intent).await;
            match quote {
                Ok(terms) => {
                    let ideal = target_time + 1000 - terms.duration_ms;
                    if now > ideal + 3000 {
                        "passed"
                    } else if now < ideal {
                        due = Some(ideal);
                        "waiting"
                    } else {
                        sqlx::query("UPDATE s001_bell_returns SET launch_at=$2 WHERE launch_source=$1 AND state IN ('waiting','observed')").bind(source).bind(ideal).execute(&self.pool).await?;
                        due = Some(ideal);
                        self.settle_return_order(sons, source, intent, &mut fleet)
                            .await?
                    }
                }
                Err(err)
                    if err.downcast_ref::<ServiceError>().is_some_and(|e| {
                        matches!(e, ServiceError::GameRejected(_) | ServiceError::NotFound)
                    }) =>
                {
                    "passed"
                }
                Err(err) => return Err(err),
            }
        };
        sqlx::query("UPDATE s001_bell_returns SET state=$2,launch_at=$3,fleet=$4 WHERE launch_source=$1 AND state IN ('waiting','observed')
            AND ($2 <> 'passed' OR $5 OR NOT EXISTS(SELECT FROM s001_bell_orders o WHERE o.source=$1 AND (o.universe,o.epoch)=(s001_bell_returns.universe,s001_bell_returns.epoch)))")
            .bind(source).bind(state).bind(due).bind(fleet).bind(already_ordered).execute(&self.pool).await?;
        Ok(())
    }
    async fn settle_return_order(
        &self,
        sons: Binding,
        source: Uuid,
        intent: FleetIntent,
        fleet: &mut Option<Uuid>,
    ) -> Result<&'static str> {
        let result = self
            .opening_order(
                sons.universe,
                sons.epoch,
                "recruiter",
                source,
                BellOrder::Launch { intent },
            )
            .await;
        let result = match result {
            Ok(result) => result,
            Err(err)
                if err
                    .downcast_ref::<StoreError>()
                    .is_some_and(|e| matches!(e, StoreError::GameRejected(_))) =>
            {
                return Ok("passed");
            }
            Err(err) => return Err(err),
        };
        Ok(match result.status {
            ReceiptStatus::Pending => "waiting",
            ReceiptStatus::Rejected { .. } => "passed",
            ReceiptStatus::Committed { result_ids, .. } => {
                let [id] = result_ids.as_slice() else {
                    return Err("unexpected attack receipt".into());
                };
                *fleet = Some(id.parse()?);
                "launched"
            }
        })
    }
}
