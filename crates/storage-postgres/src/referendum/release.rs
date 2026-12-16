use super::*;

impl PgStore {
    pub(super) async fn release_shares(&self, u: Uuid, e: Uuid, phase: &str) -> Result<()> {
        if !matches!(phase, "claim" | "release") {
            return Ok(());
        }
        let recipients:Vec<Uuid>=sqlx::query_scalar(
            "SELECT account FROM s001_shares s JOIN s001_captains USING(universe,epoch,account,player)
             WHERE (universe,epoch)=($1,$2) AND ($3='release' OR EXISTS(SELECT FROM s001_reserve_events r
                WHERE (r.universe,r.epoch,r.account,r.role)=($1,$2,s.account,'claim')))
             AND NOT EXISTS(SELECT FROM s001_reserve_events r
                WHERE (r.universe,r.epoch,r.account,r.role)=($1,$2,s.account,'delivery'))
             ORDER BY account")
            .bind(u).bind(e).bind(phase).fetch_all(self.worker_pool()?).await?;
        let mut failure = None;
        for account in recipients {
            if let Err(err) = Box::pin(self.release_share(u, e, account)).await {
                failure.get_or_insert(err);
            }
        }
        failure.map_or(Ok(()), Err)
    }

    // Use the same ordered inventory edit as salvage relief. Do not cross a due
    // arrival or battle. The normal executor drains it before a later tick.
    async fn release_share(&self, u: Uuid, e: Uuid, account: Uuid) -> Result<()> {
        let mut tx = self.begin_unlocked(self.worker_pool()?).await?;
        crate::pools::world_edit_gate(&mut tx, true).await?;
        let Some(v) = election(&mut tx, u, e, false).await? else {
            return Ok(());
        };
        if v.stopped {
            return Ok(());
        }
        let choice = match v.phase() {
            "release" => v.allocation().to_owned(),
            "claim" => {
                let Some(c) = sqlx::query_scalar::<_, String>(
                    "SELECT choice FROM s001_reserve_events
                    WHERE (universe,epoch,account,role)=($1,$2,$3,'claim')",
                )
                .bind(u)
                .bind(e)
                .bind(account)
                .fetch_optional(&mut *tx)
                .await?
                else {
                    return Ok(());
                };
                c
            }
            _ => return Ok(()),
        };
        let at = crate::ordering::now(&mut tx).await?;
        if sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT FROM pending_inputs WHERE universe=$1 AND at_ms<=$2)",
        )
        .bind(u)
        .bind(at)
        .fetch_one(&mut *tx)
        .await?
        {
            return Ok(());
        }
        let (kind, quantity) = if choice == "freight" {
            ("LargeCargo", CARGOS)
        } else {
            ("Cruiser", CRUISERS)
        };
        let Some((source,player,coordinates))=sqlx::query_as::<_,(Uuid,Uuid,String)>(
            "INSERT INTO s001_reserve_events(universe,epoch,account,player,role,choice,at_ms,sons,planet,coordinates,quantity)
             SELECT s.universe,s.epoch,s.account,s.player,'delivery',$4,$5,c.sons,b.id,
                    concat_ws(':',b.galaxy,b.system,b.position),$6
             FROM s001_shares s JOIN s001_captains c USING(universe,epoch,account,player)
             JOIN bodies b ON (b.universe,b.owner,b.kind)=(s.universe,s.player,'Planet')
             WHERE (s.universe,s.epoch,s.account)=($1,$2,$3)
             ORDER BY b.galaxy,b.system,b.position LIMIT 1
             ON CONFLICT(universe,epoch,account,role) DO NOTHING RETURNING source,player,coordinates")
            .bind(u).bind(e).bind(account).bind(&choice).bind(v.at).bind(quantity as i32)
            .fetch_optional(&mut *tx).await? else{return Ok(())};
        let universe = UniverseId(u);
        let rules = crate::facts::rules(&mut tx, universe).await?;
        crate::world_edit::fence_world_edits(&mut tx, universe, at).await?;
        let step = OrderedInput {
            schema_version: 4,
            protocol: 4,
            id: InputId(source),
            universe,
            epoch: Epoch(e),
            actor: Actor::Scheduler,
            at,
            phase: 1,
            sequence: crate::ordering::next_sequence(&mut tx, universe).await?,
            profile_hash: rules.hash.clone(),
            payload: Input::Command(Command::RecallFleet {
                fleet: FleetId::default(),
            }),
        };
        let edit = serde_json::from_value(
            json!({"op":"give","planet":coordinates,"ships":{(kind):quantity}}),
        )?;
        crate::salvage::seed::apply_edit(&mut tx, &rules, &step, player, edit).await?;
        tx.commit().await?;
        Ok(())
    }
}
