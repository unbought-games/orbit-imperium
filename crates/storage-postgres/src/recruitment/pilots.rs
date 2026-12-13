use super::*;

const CANDIDATES:&str="SELECT bp.player,b.galaxy,b.system, i.item->>'id' AS ship,
    bp.sleep_start_utc_minute FROM bot_participation bp
    JOIN universe_memberships m USING(universe,player,account)
    JOIN player_policies p ON (p.universe,p.id)=(bp.universe,bp.player)
    JOIN bodies b ON (b.universe,b.owner)=(bp.universe,bp.player)
    JOIN inventories i ON (i.body,i.owner)=(b.id,b.owner)
    WHERE bp.universe=$1 AND bp.retired_at IS NULL AND b.kind='Planet'
      AND p.data->'vacation'='false'::jsonb AND p.data->>'lifecycle'='Active'
      AND coalesce((p.data->>'gameplay_ban_until')::bigint,0)<=$3
      AND NOT EXISTS(SELECT FROM alliance_memberships WHERE (universe,epoch,player)=($1,$2,bp.player))
      AND NOT EXISTS(SELECT FROM alliance_applications WHERE (universe,epoch,player)=($1,$2,bp.player))
      AND i.item->>'kind'='Ship' AND i.count>0 AND (b.amounts->>'deuterium')::bigint>=5000000000
      AND i.item->>'id' IN ('SmallCargo','LargeCargo','LightFighter','HeavyFighter','Cruiser','Battleship')
    ORDER BY b.galaxy,abs(b.system-50),bp.admission_order,b.id";

impl PgStore {
    pub async fn schedule_recruitment(
        &self,
        u: UniverseId,
        e: Epoch,
        start: i64,
        second: i64,
    ) -> Result<()> {
        let mut tx = self.begin_unlocked(&self.pool).await?;
        crate::pools::world_edit_gate(&mut tx, true).await?;
        let inserted = sqlx::query(
            "INSERT INTO s001_recruitment(universe,epoch,start_ms,second_ms)
            SELECT universe,epoch,$3,$4 FROM s001_opening_bell WHERE (universe,epoch)=($1,$2)
            AND s001_opening_beat($1,$2)='salvage' ON CONFLICT DO NOTHING",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(start)
        .bind(second)
        .execute(&mut *tx)
        .await?
        .rows_affected();
        if inserted == 0 {
            let matches:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM s001_recruitment WHERE (universe,epoch,start_ms,second_ms)=($1,$2,$3,$4) AND s001_opening_beat($1,$2)='salvage')")
                .bind(u.0).bind(e.0).bind(start).bind(second).fetch_one(&mut *tx).await?;
            return if matches {
                Ok(())
            } else {
                Err("check the installed season, epoch and original schedule".into())
            };
        }
        let at = crate::ordering::now(&mut tx).await?;
        let rules = crate::facts::rules(&mut tx, u).await?;
        if !holding_enabled(&rules) {
            return Err("allied Hold must be enabled".into());
        }
        let enabled: bool = sqlx::query_scalar(
            "SELECT (bots->>'enabled')::boolean FROM universe_policies_v2 WHERE universe=$1",
        )
        .bind(u.0)
        .fetch_one(&mut *tx)
        .await?;
        if !enabled {
            return Err("enable the ordinary bot policy before scheduling".into());
        }
        let mut cargo = Vec::new();
        let mut escorts = Vec::new();
        for candidate in sqlx::query(CANDIDATES)
            .bind(u.0)
            .bind(e.0)
            .bind(at)
            .fetch_all(&mut *tx)
            .await?
        {
            let fuel = matches!(
                candidate.try_get::<&str, _>("ship")?,
                "SmallCargo" | "LargeCargo"
            );
            let when = if fuel { start } else { second };
            let sleep = candidate.try_get::<i32, _>("sleep_start_utc_minute")? as u16;
            let awake = bot_awake_at(when, sleep);
            let pilots = if fuel { &mut cargo } else { &mut escorts };
            pilots.push((awake, candidate.try_get::<Uuid, _>("player")?));
        }
        cargo.sort_by_key(|p| p.0);
        escorts.sort_by_key(|p| p.0);
        let pair = cargo
            .iter()
            .find_map(|(_, p)| escorts.iter().find(|(_, q)| q != p).map(|(_, q)| (*p, *q)));
        let fuel = pair.map(|p| p.0).or_else(|| cargo.first().map(|p| p.1));
        let guard = pair
            .map(|p| p.1)
            .or_else(|| escorts.iter().find(|p| Some(p.1) != fuel).map(|p| p.1));
        if fuel.is_none() || guard.is_none() {
            if sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT FROM pending_inputs WHERE universe=$1 AND at_ms<=$2)",
            )
            .bind(u.0)
            .bind(at)
            .fetch_one(&mut *tx)
            .await?
            {
                return Err("let the worker finish due inputs and retry scheduling".into());
            }
            crate::world_edit::fence_world_edits(&mut tx, u, at).await?;
        }
        for (duty, pilot) in [("fuel", fuel), ("guard", guard)] {
            let player = match pilot {
                Some(id) => id,
                None => {
                    crate::bots::admission(&mut tx, u).await?;
                    let input = OrderedInput {
                        schema_version: 4,
                        protocol: 4,
                        id: InputId(Uuid::new_v4()),
                        universe: u,
                        epoch: e,
                        actor: Actor::Scheduler,
                        at,
                        phase: 1,
                        sequence: crate::ordering::next_sequence(&mut tx, u).await?,
                        profile_hash: rules.hash.clone(),
                        payload: Input::Command(Command::RecallFleet {
                            fleet: FleetId::default(),
                        }),
                    };
                    fallback(&mut tx, &input, &rules, duty).await?
                }
            };
            sqlx::query("INSERT INTO s001_recruits(universe,epoch,duty,player,fallback) VALUES($1,$2,$3,$4,$5)")
                .bind(u.0).bind(e.0).bind(duty).bind(player).bind(pilot.is_none()).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub(super) async fn pilot_step(
        &self,
        sender: Binding,
        alliance: Uuid,
        duty: &str,
    ) -> Result<()> {
        let (u, e) = (sender.universe.0, sender.epoch.0);
        let mut tx = self.begin_tx(&self.pool).await?;
        let at = crate::ordering::now(&mut tx).await?;
        let Some(row)=sqlx::query("SELECT r.player,m.account,r.joined_at,bp.sleep_start_utc_minute FROM s001_recruits r
            JOIN universe_memberships m USING(universe,player) JOIN bot_participation bp USING(universe,player,account)
            JOIN s001_recruitment c USING(universe,epoch) JOIN s001_opening o USING(universe,epoch)
            WHERE (r.universe,r.epoch,r.duty)=($1,$2,$3) AND bp.retired_at IS NULL AND s001_recruiting($1,$2)
            AND (r.duty='fuel' OR (c.second_ms<=s001_opening_now(o.rehearsal_ms) AND EXISTS(SELECT FROM s001_recruits f
                WHERE (f.universe,f.epoch,f.duty)=($1,$2,'fuel') AND f.joined_at/86400000 < $4::bigint/86400000)))")
            .bind(u).bind(e).bind(duty).bind(at).fetch_optional(&mut *tx).await? else{return Ok(())};
        let b = Binding {
            player: PlayerId(row.try_get("player")?),
            account: AccountId(row.try_get("account")?),
            ..sender
        };
        let id = command_id(&mut tx).await?;
        tx.commit().await?;
        if row.try_get::<Option<i64>, _>("joined_at")?.is_none() {
            if bot_awake_at(at, row.try_get::<i32, _>("sleep_start_utc_minute")? as u16) > at {
                return Ok(());
            }
            self.commit_campaign_alliance(
                AllianceCommandRequest {
                    context: context(b),
                    command_id: id,
                    expected_revision: None,
                    action: AllianceAction::Join { alliance },
                },
                true,
            )
            .await?;
        }
        let order = self.pilot_order(b, duty).await;
        let mut tx = self.begin_tx(&self.pool).await?;
        crate::holding::lock(&mut tx, b.universe, b.epoch).await?;
        if !active(&mut tx, b).await? {
            return Ok(());
        }
        let name:Option<String>=sqlx::query_scalar("SELECT n.name FROM s001_recruits r JOIN alliance_memberships m USING(universe,epoch,player)
            JOIN universe_memberships p USING(universe,player) JOIN accounts n ON n.id=p.account
            WHERE (r.universe,r.epoch,r.player,m.alliance)=($1,$2,$3,$4) AND r.joined_at IS NOT NULL AND r.announced_at IS NULL FOR UPDATE OF r")
            .bind(u).bind(e).bind(b.player.0).bind(alliance).fetch_optional(&mut *tx).await?;
        if let Some(name) = name
            && self
                .opening_radio(
                    &mut tx,
                    sender,
                    format!(
                        "{name} has joined the Sons of the Last Sun. Look for our colors in Galaxy."
                    ),
                )
                .await?
        {
            sqlx::query(
                "UPDATE s001_recruits SET announced_at=$4 WHERE (universe,epoch,player)=($1,$2,$3)",
            )
            .bind(u)
            .bind(e)
            .bind(b.player.0)
            .bind(at)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        order
    }
}

async fn fallback(tx: &mut Tx<'_>, i: &OrderedInput, rules: &Ruleset, duty: &str) -> Result<Uuid> {
    // Never attach a campaign pilot to a pre-existing account.
    let prefix = if duty == "fuel" {
        "red kestrel"
    } else {
        "grey heron"
    };
    let name = format!("{prefix} {}", &i.id.0.simple().to_string()[..6]);
    if sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT FROM accounts WHERE name=$1)")
        .bind(&name)
        .fetch_one(&mut **tx)
        .await?
    {
        return Err("pilot name occupied".into());
    }
    let member = crate::world_edit::players::add_member(
        tx,
        i,
        rules,
        &WorldEdit {
            op: "add-bot".into(),
            user: Some(name.clone()),
            ..Default::default()
        },
        false,
    )
    .await?;
    let ships = if duty == "fuel" {
        json!({"SmallCargo":2})
    } else {
        json!({"Cruiser":2})
    };
    crate::salvage::seed::edit(tx,rules,i,"pilot",json!({"op":"give","user":name,"planet":member["planet"],"ships":ships,
        "research":{"CombustionDrive":6,"ImpulseDrive":6,"ComputerTechnology":2},"resources":{"deuterium":25000}})).await?;
    Ok(sqlx::query_scalar("SELECT player FROM bot_participation b JOIN accounts a ON a.id=b.account WHERE universe=$1 AND a.name=$2")
        .bind(i.universe.0).bind(name).fetch_one(&mut **tx).await?)
}
