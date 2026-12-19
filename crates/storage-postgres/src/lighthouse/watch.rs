use super::*;

const CADENCE: i64 = 600_000;
#[derive(Clone, Copy)]
struct Watch {
    b: Binding,
    base: BodyId,
    wave: i64,
    planet: BodyId,
    player: PlayerId,
    id: Uuid,
    at: i64,
}
impl Watch {
    fn fleet(self, attack: bool) -> FleetIntent {
        use ShipType::*;
        let ships = if attack {
            vec![(Battleship, self.wave), (Cruiser, self.wave / 2)]
        } else {
            vec![(EspionageProbe, 1)]
        };
        FleetIntent {
            keel_defenses: false,
            origin: self.base,
            destination: MissionDestination::Body {
                id: self.planet,
                expected_kind: BodyKind::Planet,
                expected_owner: self.player,
            },
            mission: if attack {
                Mission::Attack
            } else {
                Mission::Espionage
            },
            ships: ships
                .into_iter()
                .map(|(ship_type, count)| ManifestStack {
                    owner: self.b.player,
                    ship_type,
                    count,
                })
                .collect(),
            speed_percent: 100,
            cargo: Resources::default(),
            attack_group: None,
            hold_hours: None,
            cargo_fill: None,
        }
    }
    async fn plan(self, tx: &mut Tx<'_>, intent: FleetIntent, expires: i64) -> Result<()> {
        let attack = intent.mission == Mission::Attack;
        sqlx::query("INSERT INTO s001_lighthouse_orders(source,attempt,attack,intent,expires) SELECT $1,$2,$3,$4,$5 FROM s001_lighthouse_attempts WHERE id=$2 AND ended_at IS NULL AND (NOT $3 OR strike IS NULL) ON CONFLICT DO NOTHING")
 .bind(Uuid::new_v4()).bind(self.id).bind(attack).bind(json!(BellOrder::Launch{intent})).bind(expires).execute(&mut **tx).await?;
        Ok(())
    }
}
impl PgStore {
    pub async fn advance_lighthouse(&self, u: UniverseId, e: Epoch) -> Result<()> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let at = now(&mut tx).await?;
        let b = opening_bell::actor(&mut tx, u, e, "recruiter").await?;
        let pass:Option<(Option<Uuid>,i64)>=sqlx::query_as("UPDATE s001_lighthouse SET next_pass=$3+15000 WHERE (universe,epoch)=($1,$2) AND s001_lighthouse_active($1,$2) AND coalesce(next_pass,0)<=$3 RETURNING base,wave")
 .bind(u.0).bind(e.0).bind(at).fetch_optional(&mut *tx).await?;
        tx.commit().await?;
        if let Some((base, wave)) = pass {
            if let Some(base) = base {
                Box::pin(self.array_relief(b, base, wave, at)).await?;
                let worlds:Vec<(Uuid,Uuid)>=sqlx::query_as("SELECT player,planet FROM s001_lighthouse_worlds w WHERE (universe,epoch)=($1,$2) AND lab AND NOT earned AND NOT sons
 AND EXISTS(SELECT FROM manufacturing_batches WHERE body=w.planet AND data->>'status'='Active' AND data->'item'->>'id'='SolarSatellite')
 UNION SELECT player,planet FROM s001_lighthouse_attempts WHERE (universe,epoch)=($1,$2) AND ended_at IS NULL ORDER BY 2")
 .bind(u.0).bind(e.0).fetch_all(&self.pool).await?;
                for (p, planet) in worlds {
                    let w = Watch {
                        b,
                        wave,
                        base: BodyId(base),
                        planet: BodyId(planet),
                        player: PlayerId(p),
                        at,
                        id: Uuid::nil(),
                    };
                    Box::pin(self.observe_array(w)).await?;
                }
            } else {
                Box::pin(self.stage_array(b)).await?;
            }
        }
        Box::pin(self.fly_array(b)).await
    }
    async fn array_relief(&self, b: Binding, base: Uuid, wave: i64, at: i64) -> Result<()> {
        let Some((source,reserve))=sqlx::query_as::<_,(Uuid,Uuid)>("SELECT deploy_source,reserve FROM s001_lighthouse WHERE (universe,epoch)=($1,$2) AND deploy_at<=$3 AND NOT refused AND reinforcement IS NULL")
        .bind(b.universe.0).bind(b.epoch.0).bind(at).fetch_optional(&self.pool).await? else{return Ok(())};
        let mut intent = Watch {
            b,
            base: BodyId(reserve),
            wave,
            planet: BodyId(base),
            player: b.player,
            id: source,
            at,
        }
        .fleet(true);
        intent.mission = Mission::Deploy;
        intent.speed_percent = 10;
        let result = Box::pin(self.opening_order(
            b.universe,
            b.epoch,
            "recruiter",
            source,
            BellOrder::Launch { intent },
        ))
        .await;
        let fleet = match result {
            Ok(receipt) => match receipt.status {
                ReceiptStatus::Pending => return Ok(()),
                ReceiptStatus::Rejected { .. } => None,
                ReceiptStatus::Committed { result_ids, .. } => Some(
                    result_ids
                        .first()
                        .ok_or("missing deployment")?
                        .parse::<Uuid>()?,
                ),
            },
            Err(err) if crate::warfare::refusal(&err) => None,
            Err(err) => return Err(err),
        };
        sqlx::query("UPDATE s001_lighthouse SET reinforcement=$2,refused=$2 IS NULL WHERE deploy_source=$1 AND reinforcement IS NULL AND NOT refused").bind(source).bind(fleet).execute(&self.pool).await?;
        Ok(())
    }
    async fn observe_array(&self, mut w: Watch) -> Result<()> {
        let (u, e, p, d, at) = (w.b.universe, w.b.epoch, w.player, w.planet, w.at);
        let mut tx = self.begin_tx(&self.pool).await?;
        let prior=sqlx::query("SELECT * FROM s001_lighthouse_attempts WHERE (universe,epoch,planet,player)=($1,$2,$3,$4) ORDER BY started_at DESC,id DESC LIMIT 1 FOR UPDATE")
 .bind(u.0).bind(e.0).bind(d.0).bind(p.0).fetch_optional(&mut *tx).await?;
        let active = prior
            .as_ref()
            .filter(|row| row.get::<Option<i64>, _>("ended_at").is_none());
        let eligible:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM s001_lighthouse_worlds WHERE (universe,epoch,planet,player)=($1,$2,$3,$4) AND lab AND NOT earned AND NOT sons)").bind(u.0).bind(e.0).bind(d.0).bind(p.0).fetch_one(&mut *tx).await?;
        let power = if eligible {
            Some(power::read(&mut tx, u, e, p, d, at).await?)
        } else {
            None
        };
        let watching = power.as_ref().is_some_and(|s| {
            s.gross < power::GOAL
                && (s.ready.is_some() || active.is_some_and(|r| r.get("published")))
        });
        if let Some(row) = active {
            w.id = row.get("id");
            let strike: Option<Uuid> = row.get("strike");
            let expired = if let Some(fleet) = strike {
                !sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT FROM mission_fleets WHERE id=$1 AND data->>'leg'='Outbound')").bind(fleet).fetch_one(&mut *tx).await?
            } else {
                false
            };
            if !watching || expired {
                sqlx::query("UPDATE s001_lighthouse_attempts SET ended_at=$2 WHERE id=$1 AND NOT EXISTS(SELECT FROM mission_fleets WHERE id=$3 AND data->>'leg'='Outbound')").bind(w.id).bind(at).bind(strike).execute(&mut *tx).await?;
                tx.commit().await?;
                return Ok(());
            }
        } else if !watching {
            return Ok(());
        }
        let s = power.unwrap();
        if active.is_none() {
            if prior
                .as_ref()
                .is_some_and(|r| r.get::<Option<Uuid>, _>("batch") == s.batch)
            {
                return Ok(());
            }
            w.id = Uuid::new_v4();
            sqlx::query("INSERT INTO s001_lighthouse_attempts(id,universe,epoch,player,planet,started_at,next_probe,batch) VALUES($1,$2,$3,$4,$5,$6,$6,$7) ON CONFLICT DO NOTHING").bind(w.id).bind(u.0).bind(e.0).bind(p.0).bind(d.0).bind(at).bind(s.batch).execute(&mut *tx).await?;
        }
        let probe = sqlx::query(
            "UPDATE s001_lighthouse_attempts SET next_probe=$2+$3 WHERE id=$1 AND next_probe<=$2",
        )
        .bind(w.id)
        .bind(at)
        .bind(CADENCE)
        .execute(&mut *tx)
        .await?;
        if probe.rows_affected() == 1 {
            w.plan(&mut tx, w.fleet(false), at + CADENCE).await?
        }
        sqlx::query("UPDATE s001_lighthouse_attempts SET batch=coalesce($2,batch) WHERE id=$1")
            .bind(w.id)
            .bind(s.batch)
            .execute(&mut *tx)
            .await?;
        if active.is_some_and(|r| r.get::<Option<Uuid>, _>("strike").is_some()) {
            tx.commit().await?;
            return Ok(());
        }
        // A regular raid already en route owns this engagement. Never pile
        // the designated wave on top of it.
        let busy:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM s001_warfare_orders o JOIN mission_fleets f ON f.id=o.result WHERE (o.universe,o.epoch,o.target)=($1,$2,$3) AND o.task IN ('raid','intercept','dock') AND f.data->>'leg'='Outbound')").bind(u.0).bind(e.0).bind(d.0).fetch_one(&mut *tx).await?;
        let seen:bool=sqlx::query_scalar("SELECT count(*)>=2 FROM s001_lighthouse_orders WHERE attempt=$1 AND NOT attack AND result IS NOT NULL").bind(w.id).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        if let Some(ready) = s.ready
            && seen
            && !busy
            && ready > at
            && ready - at <= 12 * 3_600_000
        {
            let mut intent = w.fleet(true);
            // Prefer maximum warning. Skip impossible intercepts; never wait for research.
            for speed in (1..=10).map(|v| v * 10) {
                intent.speed_percent = speed;
                let duration = match self.opening_quote(w.b, &intent).await {
                    Ok(q) => q.duration_ms,
                    Err(e) if crate::warfare::refusal(&e) => continue,
                    Err(e) => return Err(e),
                };
                if duration + 30_000 >= ready - at {
                    continue;
                }
                if speed == 10 && ready - at - duration > 1_200_000 {
                    return Ok(());
                }
                let mut tx = self.begin_tx(&self.pool).await?;
                w.plan(&mut tx, intent, (ready - duration).min(at + 30_000))
                    .await?;
                tx.commit().await?;
                break;
            }
        }
        Ok(())
    }
    async fn fly_array(&self, b: Binding) -> Result<()> {
        let rows=sqlx::query("SELECT o.* FROM s001_lighthouse_orders o JOIN s001_lighthouse_attempts a ON a.id=o.attempt WHERE (a.universe,a.epoch)=($1,$2) AND o.result IS NULL AND NOT o.rejected ORDER BY o.attack DESC,o.source")
 .bind(b.universe.0).bind(b.epoch.0).fetch_all(&self.pool).await?;
        for r in rows {
            let source = r.get("source");
            let order = serde_json::from_value(r.get("intent"))?;
            let id =
                match Box::pin(self.opening_order(b.universe, b.epoch, "recruiter", source, order))
                    .await
                {
                    Ok(receipt) => match receipt.status {
                        ReceiptStatus::Pending => continue,
                        ReceiptStatus::Rejected { .. } => None,
                        ReceiptStatus::Committed { result_ids, .. } => Some(
                            result_ids
                                .first()
                                .ok_or("missing flight")?
                                .parse::<Uuid>()?,
                        ),
                    },
                    Err(err) if crate::warfare::refusal(&err) => None,
                    Err(err) => return Err(err),
                };
            let mut tx = self.begin_tx(&self.pool).await?;
            sqlx::query("UPDATE s001_lighthouse_orders SET result=$2,rejected=$2 IS NULL WHERE source=$1 AND result IS NULL AND NOT rejected")
 .bind(source).bind(id).execute(&mut *tx).await?;
            tx.commit().await?;
        }
        self.array_letters(b).await
    }
    async fn array_letters(&self, b: Binding) -> Result<()> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let rows=sqlx::query("UPDATE s001_lighthouse_attempts SET warned=true WHERE (universe,epoch)=($1,$2) AND strike IS NOT NULL AND NOT warned RETURNING player").bind(b.universe.0).bind(b.epoch.0).fetch_all(&mut *tx).await?;
        if !rows.is_empty() {
            crate::social::lock(&mut tx, b).await?;
            let at = now(&mut tx).await?;
            for row in rows {
                let player = PlayerId(row.get("player"));
                if crate::social::blocked(&mut tx, b, player).await? {
                    continue;
                }
                let action = SocialAction::Send {
                    player,
                    body: "We counted the lights on your planet. Start taking them down.".into(),
                };
                let message = crate::social::commands::apply(&mut tx, b, &action, at).await?;
                crate::social::invalidate_social(&mut tx, b, &action, message).await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }
}
