use super::*;

impl PgStore {
    pub async fn mobilization_control(
        &self,
        u: Uuid,
        e: Uuid,
        verb: &str,
        start: Option<i64>,
        kits: Option<i64>,
    ) -> Result<Value> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let dev = crate::opening_control::scope(&mut tx, u, e).await?;
        if kits.is_some_and(|k| !(1..=100_000).contains(&k)) {
            return Err("expected 1–100000 satellite kits".into());
        }
        match (verb, start, kits) {
            ("schedule", Some(ms), Some(n)) => {
                if !dev && !(1_797_638_400_000..END).contains(&ms) {
                    return Err("start must be on or after December 19, 2026 00:00 UTC and before January 3, 2027 20:00 UTC".into());
                }
                let result=sqlx::query("INSERT INTO s001_mobilization(universe,epoch,start_ms,kits)
                    SELECT universe,epoch,$3,$4 FROM s001_opening JOIN s001_salvage USING(universe,epoch)
                    WHERE (universe,epoch)=($1,$2) AND salvage_ms<=$3
                    ON CONFLICT(universe,epoch) DO UPDATE SET start_ms=excluded.start_ms
                    WHERE (s001_mobilization.start_ms,s001_mobilization.kits)=(excluded.start_ms,excluded.kits)")
                    .bind(u).bind(e).bind(ms).bind(n).execute(&mut *tx).await?;
                if result.rows_affected() != 1 {
                    return Err("missing salvage or incompatible schedule".into());
                }
            }
            ("stop" | "resume", None, None) => {
                let result=sqlx::query("UPDATE s001_mobilization m SET stopped=$3,withheld=$3 AND (m.withheld OR s001_opening_now(o.rehearsal_ms)<m.start_ms)
                    FROM s001_opening o WHERE (m.universe,m.epoch)=($1,$2) AND (o.universe,o.epoch)=($1,$2)")
                    .bind(u).bind(e).bind(verb=="stop").execute(&mut *tx).await?;
                if result.rows_affected() != 1 {
                    return Err("no schedule".into());
                }
            }
            ("advance", None, None) => {
                let sources:Vec<Uuid>=sqlx::query_scalar("SELECT source FROM s001_supply WHERE (universe,epoch)=($1,$2) AND delivered_at IS NULL")
                    .bind(u).bind(e).fetch_all(&mut *tx).await?;
                tx.commit().await?;
                for source in sources {
                    Box::pin(self.release_supply(source)).await?;
                }
                tx = self.begin_tx(&self.pool).await?;
            }
            ("status", None, _) => {}
            _ => return Err("invalid mobilization arguments".into()),
        }
        let schedule: Option<Value> = sqlx::query_scalar(
            "SELECT to_jsonb(m) FROM s001_mobilization m WHERE (universe,epoch)=($1,$2)",
        )
        .bind(u)
        .bind(e)
        .fetch_optional(&mut *tx)
        .await?;
        let orders:Vec<Value>=sqlx::query_scalar("SELECT to_jsonb(s) FROM s001_supply s WHERE (universe,epoch)=($1,$2) ORDER BY ordered_at").bind(u).bind(e).fetch_all(&mut *tx).await?;
        let captains:Vec<(Uuid,Uuid,bool)>=sqlx::query_as("SELECT c.account,c.player,n.source IS NOT NULL FROM s001_industrial_crews c LEFT JOIN s001_nanites n USING(universe,epoch,account) WHERE (c.universe,c.epoch)=($1,$2) ORDER BY c.player")
            .bind(u).bind(e).fetch_all(&mut *tx).await?;
        let r = crate::facts::rules(&mut tx, UniverseId(u)).await?;
        let mut crews = vec![];
        let mut wave = None;
        let mut ready_accounts = 0;
        let mut freight = 0i64;
        let mut ceiling = Resources::default();
        let quantity = kits.or_else(|| schedule.as_ref()?["kits"].as_i64());
        for (account, player, spent) in captains {
            let b = Binding {
                account: AccountId(account),
                player: PlayerId(player),
                universe: UniverseId(u),
                epoch: Epoch(e),
            };
            let s = state(&mut tx, b, &r).await?;
            let yards = yard::compare(&s, &r, crate::ordering::now(&mut tx).await?)?;
            if let (Some(k), Some(body)) = (
                quantity,
                s.bodies.values().find(|b| b.kind == BodyKind::Planet),
            ) {
                wave = Some(yard::whole(
                    manufacture_terms(body, supply::SAT, k, &r)?.paid(),
                ));
            }
            if !spent && yards.iter().any(|y| y.ready) {
                ready_accounts += 1;
                // At most one installation per account. Take each resource's
                // highest exposure across that account's eligible planets.
                let mut total = ceiling.values();
                for (i, value) in total.iter_mut().enumerate() {
                    let worst = yards
                        .iter()
                        .filter(|y| y.ready)
                        .map(|y| y.value.values()[i] + y.aid.values()[i])
                        .max()
                        .unwrap_or_default();
                    *value = value.checked_add(worst).ok_or("grant budget overflow")?;
                }
                ceiling = Resources::from_values(total);
            }
            for y in &yards {
                freight = freight.checked_add(y.freight).ok_or("freight overflow")?;
            }
            crews.push(json!({"player":player,"spent":spent,"yards":yards}));
        }
        tx.commit().await?;
        Ok(json!({
            "schedule":schedule,"humans":crews.len(),"crews":crews,"orders":orders,
            "ready_accounts":ready_accounts,"ready_cost_ceiling":ceiling,"stationed_freight":freight,
            "kits_per_wave":quantity,"maximum_per_wave":wave
        }))
    }
}
