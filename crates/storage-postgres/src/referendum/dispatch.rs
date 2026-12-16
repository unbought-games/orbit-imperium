use super::*;
use crate::opening_bell::actor;

fn utc(ms: i64) -> Result<String> {
    Ok(chrono::DateTime::from_timestamp_millis(ms)
        .ok_or("invalid deadline")?
        .format("%b %e, %H:%M UTC")
        .to_string())
}

impl Election {
    fn result(&self) -> String {
        format!(
            "{} for a council, {} for independence.",
            self.council, self.independent
        )
    }
    fn announcement(&self) -> Result<String> {
        Ok(match self.phase() {
            "mandate" => format!(
                "I heard it too, arcanis. If we answer, who might follow that signal home? We have {} Large Cargos in the yard. Does a council give the order, or does each captain decide? Vote in the Galaxy mission log by {}.",
                self.shares * CARGOS,
                utc(self.close)?
            ),
            "resolution" => format!(
                "{} Freighters or escorts for everyone? Every captain can vote in the Galaxy mission log until {}. Freight wins a tie or an empty vote.",
                self.result(),
                utc(self.end())?
            ),
            "claim" => format!(
                "{} Each captain can now claim {CARGOS} Large Cargos or {CRUISERS} Cruisers in the Galaxy mission log.",
                self.result()
            ),
            _ => format!(
                "{} The council voted {} for freight, {} for escorts. The yard will issue {} to every empire on the roll.",
                self.result(),
                self.freight,
                self.escorts,
                if self.allocation() == "freight" {
                    format!("{CARGOS} Large Cargos")
                } else {
                    format!("{CRUISERS} Cruisers")
                }
            ),
        })
    }
    fn letter(&self) -> Result<String> {
        Ok(match self.phase() {
            "mandate" => format!(
                "**Who speaks for Andromeda?**\n\nThe Sons played a human distress call from the wreckage. They fear a reply could lead someone home. My crews have plating on the dock. Do we give a council one order over our spare ships, or let each captain choose?\n\nVote privately by {}. Only a majority of votes cast can form a council. Your vote is final. Everyone keeps a share, even if they sit this out.",
                utc(self.close)?
            ),
            "resolution" => format!(
                "**The council has the floor.** {}\n\nEven if you voted against it, you can help decide. Every captain gets {CARGOS} Large Cargos to haul supplies or every captain gets {CRUISERS} Cruisers to guard them. Vote privately by {}. A tie or no votes releases freight.",
                self.result(),
                utc(self.end())?
            ),
            _ => self.announcement()?,
        })
    }
}

impl PgStore {
    pub async fn advance_referendums(&self) -> Result<()> {
        let scopes:Vec<(Uuid,Uuid)>=sqlx::query_as("SELECT universe,epoch FROM s001_referendum r JOIN s001_opening USING(universe,epoch)
            WHERE NOT stopped AND s001_opening_beat(universe,epoch)='salvage' AND s001_opening_now(rehearsal_ms)>=start_ms")
            .fetch_all(self.worker_pool()?).await?;
        for (u, e) in scopes {
            let mut tx = self.begin_tx(self.worker_pool()?).await?;
            let Some(v) = election(&mut tx, u, e, true).await? else {
                continue;
            };
            if v.stopped {
                continue;
            }
            tx.commit().await?;
            // Delivery and correspondence recover independently. A disabled
            // room cannot hold the ships, and stale floor speeches expire.
            let release = self.release_shares(u, e, v.phase()).await;
            let radio = self.floor(u, e).await;
            let mail = self.letters(u, e, v.phase()).await;
            release?;
            radio?;
            mail?;
        }
        Ok(())
    }

    async fn floor(&self, u: Uuid, e: Uuid) -> Result<()> {
        let mut tx = self.begin_tx(self.worker_pool()?).await?;
        let Some(v) = election(&mut tx, u, e, false).await? else {
            return Ok(());
        };
        if v.stopped {
            return Ok(());
        }
        let mut lines = vec![];
        if v.phase() == "mandate" {
            lines.push(("distress","recruiter","You said you were taking them home, arcanis.\nThen listen to what we recovered from the wreckage.\nThat's a human distress signal.\nExplain to me what a human distress signal is doing on the other side of that goddamn wormhole.".to_owned()));
        }
        lines.push((v.phase(), "tern", v.announcement()?));
        for (scene, role, line) in lines {
            let sender = actor(&mut tx, UniverseId(u), Epoch(e), role).await?;
            if reserve_dispatch(&mut tx, sender, scene, sender.player, v.at).await?
                && !self.opening_radio(&mut tx, sender, line).await?
            {
                return Ok(());
            }
        }
        tx.commit().await?;
        Ok(())
    }

    async fn letters(&self, u: Uuid, e: Uuid, phase: &str) -> Result<()> {
        let players:Vec<Uuid>=sqlx::query_scalar(
            "SELECT player FROM s001_shares s JOIN s001_captains USING(universe,epoch,account,player)
            WHERE (universe,epoch)=($1,$2) AND NOT EXISTS(SELECT FROM s001_referendum_dispatches d
             WHERE (d.universe,d.epoch,d.scene,d.recipient)=($1,$2,$3,s.player)) ORDER BY player")
            .bind(u).bind(e).bind(phase).fetch_all(self.worker_pool()?).await?;
        let mut failure = None;
        for player in players {
            if let Err(err) = self.letter(u, e, phase, PlayerId(player)).await {
                failure.get_or_insert(err);
            }
        }
        failure.map_or(Ok(()), Err)
    }

    async fn letter(&self, u: Uuid, e: Uuid, phase: &str, player: PlayerId) -> Result<()> {
        let mut tx = self.begin_tx(self.worker_pool()?).await?;
        let Some(v) = election(&mut tx, u, e, false).await? else {
            return Ok(());
        };
        if v.stopped || v.phase() != phase {
            return Ok(());
        }
        let sender = actor(&mut tx, UniverseId(u), Epoch(e), "tern").await?;
        crate::social::lock(&mut tx, sender).await?;
        if !reserve_dispatch(&mut tx, sender, phase, player, v.at).await? {
            return Ok(());
        }
        if crate::social::blocked(&mut tx, sender, player).await? {
            sqlx::query("UPDATE s001_referendum_dispatches SET blocked=true WHERE (universe,epoch,scene,recipient)=($1,$2,$3,$4)")
                .bind(u).bind(e).bind(phase).bind(player.0).execute(&mut *tx).await?;
        } else {
            let (slug,planet):(String,Uuid)=sqlx::query_as("SELECT universe_name_key(u.name),b.id
              FROM s001_captains c JOIN universes u ON u.id=c.universe JOIN bodies b ON (b.universe,b.owner)=(c.universe,c.player)
              WHERE (c.universe,c.epoch,c.player,b.kind)=($1,$2,$3,'Planet') ORDER BY b.galaxy,b.system,b.position LIMIT 1")
                .bind(u).bind(e).bind(player.0).fetch_one(&mut *tx).await?;
            let body = format!(
                "{}\n\n[Open the Galaxy mission log](/u/{slug}/b/{planet}/galaxy#salvage-log)",
                v.letter()?
            );
            let id = crate::opening_worker::command_id(&mut tx).await?;
            self.commit_social_in(
                &mut tx,
                SocialCommandRequest {
                    context: QueryContext {
                        binding: sender,
                        request_id: id,
                    },
                    command_id: id,
                    action: SocialAction::Send { player, body },
                },
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

async fn reserve_dispatch(
    tx: &mut Tx<'_>,
    b: Binding,
    scene: &str,
    recipient: PlayerId,
    at: i64,
) -> Result<bool> {
    Ok(sqlx::query(
        "INSERT INTO s001_referendum_dispatches(universe,epoch,scene,recipient,at_ms)
        VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(scene)
    .bind(recipient.0)
    .bind(at)
    .execute(&mut **tx)
    .await?
    .rows_affected()
        == 1)
}
