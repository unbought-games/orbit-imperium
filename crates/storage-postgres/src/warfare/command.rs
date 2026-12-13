use super::*;
use ShipType::{Battleship, Cruiser, EspionageProbe, LargeCargo};

#[derive(Clone, Copy)]
pub(super) struct Target(pub BodyId, pub PlayerId);
impl Post {
    fn flight(
        self,
        origin: BodyId,
        target: Target,
        mission: Mission,
        ships: &[(ShipType, i64)],
    ) -> FleetIntent {
        FleetIntent {
            origin,
            destination: MissionDestination::Body {
                id: target.0,
                expected_kind: BodyKind::Planet,
                expected_owner: target.1,
            },
            mission,
            ships: ships
                .iter()
                .filter(|(_, n)| *n > 0)
                .map(|&(ship_type, count)| ManifestStack {
                    ship_type,
                    count,
                    owner: self.b.player,
                })
                .collect(),
            speed_percent: 100,
            cargo: Resources::default(),
            attack_group: None,
            hold_hours: None,
            cargo_fill: None,
        }
    }
    async fn periodic(self, tx: &mut Tx<'_>, yard: Option<Target>) -> Result<()> {
        let (u, e) = (self.b.universe.0, self.b.epoch.0);
        let slot = self.elapsed / (3 * HOUR);
        let depots: Vec<Uuid> = sqlx::query_scalar(
            "SELECT d.body FROM s001_warfare_depots d JOIN bodies b ON b.id=d.body
            WHERE (d.universe,d.epoch,b.owner)=($1,$2,$3) ORDER BY b.system,b.position",
        )
        .bind(u)
        .bind(e)
        .bind(self.b.player.0)
        .fetch_all(&mut **tx)
        .await?;
        for (i, body) in depots.into_iter().enumerate() {
            // Alternate posts after the opening wave. A missed shift never backfills.
            let day = slot / 8;
            if day > 0 && day % 2 != i as i64 {
                continue;
            }
            let mut intent = self.flight(
                self.vigil,
                Target(BodyId(body), self.b.player),
                Mission::Deploy,
                &[(LargeCargo, 2), (Cruiser, 4)],
            );
            intent.cargo = Resources::from_values([14_000 * SCALE, 8_000 * SCALE, 18_000 * SCALE]);
            self.plan(
                tx,
                Plan::new(
                    self.key(&format!("deploy:{body}:{day}")),
                    "reinforce",
                    BellOrder::Launch { intent },
                    self.now,
                ),
            )
            .await?;
        }
        let port:Option<(Uuid,Uuid)>=sqlx::query_as("SELECT b.id,b.owner FROM bodies b JOIN player_policies p ON (b.universe,b.owner)=(p.universe,p.id)
          JOIN s001_opening_bell v ON (v.universe,v.epoch)=(b.universe,$2)
          WHERE b.universe=$1 AND b.galaxy=1 AND b.kind='Planet' AND p.data->>'lifecycle'='Active' AND p.data->>'vacation'='false'
          AND NOT EXISTS(SELECT FROM s001_opening_actors a WHERE (a.universe,a.epoch,a.player)=($1,$2,b.owner))
          AND NOT EXISTS(SELECT FROM bot_participation WHERE universe=$1 AND player=b.owner)
          AND NOT EXISTS(SELECT FROM alliance_memberships a WHERE (a.universe,a.epoch,a.player,a.alliance)=($1,$2,b.owner,v.alliance))
          AND EXISTS(SELECT FROM s001_salvage_assignments x WHERE (x.universe,x.epoch,x.sponsor)=($1,$2,b.owner))
          ORDER BY (SELECT max(due_at) FROM s001_warfare_orders o WHERE o.universe=$1 AND o.epoch=$2 AND o.player=b.owner AND task='probe') NULLS FIRST,
          md5(b.id::text||$3::bigint::text) LIMIT 1").bind(u).bind(e).bind(slot).fetch_optional(&mut **tx).await?;
        if let Some((body, owner)) = port {
            let target = Target(BodyId(body), PlayerId(owner));
            let intent = self.flight(
                self.vigil,
                target,
                Mission::Espionage,
                &[(EspionageProbe, 3)],
            );
            self.plan(
                tx,
                Plan::new(
                    self.key(&format!("probe:{slot}")),
                    "probe",
                    BellOrder::Launch { intent },
                    self.now,
                ),
            )
            .await?;
            if yard.is_none() && slot % 4 == 0 {
                self.scan(
                    tx,
                    "sweep",
                    self.key(&format!("sweep:{slot}")),
                    target,
                    None,
                )
                .await?;
            }
        }
        if let Some(yard) = yard {
            self.scan(tx, "yard", self.key(&format!("yard:{slot}")), yard, None)
                .await?;
            if slot % 2 == 0 {
                let intent =
                    self.flight(self.vigil, yard, Mission::Espionage, &[(EspionageProbe, 3)]);
                self.plan(
                    tx,
                    Plan::new(
                        self.key(&format!("dock-probe:{slot}")),
                        "dock-probe",
                        BellOrder::Launch { intent },
                        self.now,
                    ),
                )
                .await?;
            }
        }
        Ok(())
    }
    pub(super) async fn scan(
        self,
        tx: &mut Tx<'_>,
        task: &'static str,
        source: Uuid,
        target: Target,
        evidence: Option<Uuid>,
    ) -> Result<()> {
        let mut plan = Plan::new(source, task, BellOrder::Scan { planet: target.0 }, self.now);
        plan.scan_owner = Some(target.1);
        plan.evidence = evidence;
        self.plan(tx, plan).await
    }
}

#[derive(Clone, Copy)]
pub(super) struct Opportunity {
    pub target: Target,
    pub strength: i64,
    pub evidence: Uuid,
    pub source: Uuid,
    pub eta: Option<i64>,
    pub dock: bool,
}
impl PgStore {
    pub(super) async fn warfare_plan(&self, p: Post) -> Result<()> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let yard = p.yard(&mut tx).await?;
        p.periodic(&mut tx, yard).await?;
        let choices = self.observations(&mut tx, p, yard).await?;
        tx.commit().await?;
        for choice in choices {
            let plan = self.price(p, choice).await?;
            let mut tx = self.begin_tx(&self.pool).await?;
            if let Some(order) = plan {
                p.plan(&mut tx, order).await?
            }
            if choice.eta.is_some() {
                sqlx::query("UPDATE s001_warfare_leads SET decided=true WHERE source=$1")
                    .bind(choice.source)
                    .execute(&mut *tx)
                    .await?;
            } else {
                sqlx::query("UPDATE s001_warfare_orders SET processed=true WHERE source=$1")
                    .bind(choice.source)
                    .execute(&mut *tx)
                    .await?;
            }
            tx.commit().await?;
        }
        Ok(())
    }
    // Try all staffed launch sites. Rank by force first, then by flight time.
    // Only the recruiter's own inventories are available to the commander.
    async fn price(&self, p: Post, c: Opportunity) -> Result<Option<Plan>> {
        let rows:Vec<(Uuid,i64,i64,i64)>=sqlx::query_as("SELECT b.id,
            coalesce(max(count) FILTER(WHERE item->>'id'='Cruiser'),0),
            coalesce(max(count) FILTER(WHERE item->>'id'='Battleship'),0),
            coalesce(max(count) FILTER(WHERE item->>'id'='LargeCargo'),0)
            FROM bodies b JOIN inventories i ON (i.body,i.owner)=(b.id,b.owner)
            WHERE b.universe=$1 AND b.owner=$2 AND (b.id=$3 OR b.id IN (SELECT body FROM s001_warfare_depots WHERE universe=$1 AND epoch=$4))
            GROUP BY b.id ORDER BY b.id").bind(p.b.universe.0).bind(p.b.player.0).bind(p.vigil.0).bind(p.b.epoch.0).fetch_all(&self.pool).await?;
        let mut best = None;
        for (id, cr, bs, lc) in rows {
            let n = c.strength.clamp(1, 24);
            let cruisers = cr.min(2 * n + 1);
            let battleships = bs.min(if n >= 4 { n } else { 0 });
            if cruisers + battleships == 0 {
                continue;
            }
            let cargos = if c.eta.is_none() { lc.min(n.min(4)) } else { 0 };
            let intent = p.flight(
                BodyId(id),
                c.target,
                Mission::Attack,
                &[
                    (Cruiser, cruisers),
                    (Battleship, battleships),
                    (LargeCargo, cargos),
                ],
            );
            let duration = match self.opening_quote(p.b, &intent).await {
                Ok(q) => q.duration_ms,
                Err(e) if refusal(&e) => continue,
                Err(e) => return Err(e),
            };
            let due = c.eta.map_or(p.now, |at| at + 1000 - duration);
            if due + 3000 < p.now || c.eta.is_some_and(|t| t <= p.now) {
                continue;
            }
            let rank = (battleships * 2 + cruisers, -duration);
            if best.as_ref().is_none_or(|(score, _)| rank > *score) {
                let task = if c.eta.is_some() {
                    "intercept"
                } else if c.dock {
                    "dock"
                } else {
                    "raid"
                };
                let mut plan = Plan::new(
                    p.key(&format!("strike:{}", c.source)),
                    task,
                    BellOrder::Launch { intent },
                    due,
                );
                if c.eta.is_some() {
                    plan.expires = due + 3000
                }
                plan.evidence = Some(c.evidence);
                plan.eta = c.eta;
                best = Some((rank, plan));
            }
        }
        Ok(best.map(|(_, plan)| plan))
    }
}
