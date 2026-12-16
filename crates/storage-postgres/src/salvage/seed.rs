use super::*;
use crate::PgStore;
use orbit_application::{WorldEdit, WorldEditError};
use orbit_engine::world_edit::coordinate_label;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use uuid::Uuid;

type Result<T> = std::result::Result<T, WorldEditError>;
const DAY: i64 = 86_400_000;

#[derive(Serialize, Deserialize)]
struct Selection {
    binding: Binding,
    wave: i32,
    relief: bool,
}

async fn day(tx: &mut Tx<'_>, u: UniverseId, e: Epoch) -> Result<Option<i32>> {
    Ok(sqlx::query_scalar(
        "SELECT ((s001_opening_now(o.rehearsal_ms)-o.salvage_ms)/86400000)::int
        FROM s001_salvage s JOIN s001_opening o USING(universe,epoch)
        WHERE (s.universe,s.epoch)=($1,$2) AND s001_opening_beat($1,$2)='salvage'",
    )
    .bind(u.0)
    .bind(e.0)
    .fetch_optional(&mut **tx)
    .await?)
}

fn nearby(
    home: Coordinates,
    max: u32,
    range: std::ops::RangeInclusive<u32>,
    occupied: &BTreeSet<Coordinates>,
    positions: std::ops::RangeInclusive<u32>,
    allow_existing: bool,
) -> Option<Coordinates> {
    (1..=max)
        .filter(|s| range.contains(&home.system.abs_diff(*s)))
        .flat_map(|system| {
            positions.clone().map(move |position| Coordinates {
                system,
                position,
                ..home
            })
        })
        .filter(|c| allow_existing || !occupied.contains(c))
        .min_by_key(|c| {
            (
                occupied.contains(c),
                galaxy_distance(home, *c),
                c.system,
                c.position,
            )
        })
}
pub(crate) async fn edit(
    tx: &mut Tx<'_>,
    rules: &Ruleset,
    input: &OrderedInput,
    tag: &str,
    values: Value,
) -> Result<InputId> {
    let mut step = input.clone();
    step.id = InputId(derived_id(input.id, tag));
    step.sequence = crate::ordering::next_sequence(tx, input.universe).await?;
    let edit: WorldEdit = serde_json::from_value(values)?;
    let owner:Uuid=sqlx::query_scalar("SELECT m.player FROM universe_memberships m JOIN accounts a ON a.id=m.account WHERE m.universe=$1 AND a.name=$2")
        .bind(input.universe.0).bind(edit.user.as_deref().ok_or("missing stock owner")?).fetch_one(&mut **tx).await?;
    apply_edit(tx, rules, &step, owner, edit).await
}

pub(crate) async fn apply_edit(
    tx: &mut Tx<'_>,
    rules: &Ruleset,
    step: &OrderedInput,
    owner: Uuid,
    edit: WorldEdit,
) -> Result<InputId> {
    let coord = orbit_engine::world_edit::coordinates(
        edit.planet.as_deref().ok_or("missing stock coordinates")?,
    )?;
    let selection = crate::scoped_facts::Selection {
        owners: BTreeSet::from([PlayerId(owner)]),
        coordinates: BTreeSet::from([coord]),
        ..Default::default()
    };
    let facts = Box::pin(crate::world::load_selected(
        tx,
        step.universe,
        step.epoch,
        rules,
        &step.payload,
        None,
        selection,
    ))
    .await?;
    let changes =
        orbit_engine::world_edit::edit_world(&facts, rules, step, &edit, Some(PlayerId(owner)))?;
    crate::commit::persist_changes(tx, step, &facts, rules, &changes, None).await?;
    crate::updates::append_updates(tx, step, None, &changes.affected_viewers).await?;
    Ok(step.id)
}
async fn deposit(
    tx: &mut Tx<'_>,
    rules: &Ruleset,
    i: &OrderedInput,
    source: &str,
    user: &str,
    coord: Coordinates,
    rich: bool,
) -> Result<()> {
    let scale = if rich { 5 } else { 1 };
    edit(
        tx,
        rules,
        i,
        source,
        json!({"op":"s001-debris","user":user,"planet":coordinate_label(coord),
        "resources":{"metal":36000*scale,"crystal":18000*scale,"deuterium":6000*scale}}),
    )
    .await?;
    Ok(())
}

impl PgStore {
    pub async fn salvage_install(&self, u: UniverseId, e: Epoch) -> Result<Value> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let exists:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM s001_opening o JOIN universes w ON (w.id,w.epoch)=(o.universe,o.epoch) WHERE (o.universe,o.epoch)=($1,$2))").bind(u.0).bind(e.0).fetch_one(&mut *tx).await?;
        if !exists {
            return Err("opening is not installed for the current universe and epoch".into());
        }
        sqlx::query("INSERT INTO s001_salvage VALUES($1,$2,$3) ON CONFLICT DO NOTHING")
            .bind(u.0)
            .bind(e.0)
            .bind(crate::ordering::now(&mut tx).await?)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        self.salvage_status(u, e).await
    }

    pub async fn salvage_status(&self, u: UniverseId, e: Epoch) -> Result<Value> {
        Ok(sqlx::query_scalar("SELECT jsonb_build_object('universe',u.id,'epoch',u.epoch,'beat',s001_opening_beat($1,$2),
            'installed',EXISTS(SELECT FROM s001_salvage WHERE (universe,epoch)=($1,$2)),
            'fields',(SELECT count(*) FROM s001_salvage_fields WHERE (universe,epoch)=($1,$2)),
            'relief_claims',(SELECT count(*) FROM s001_salvage_relief WHERE (universe,epoch)=($1,$2)),
            'sample_buoy',(SELECT jsonb_build_object('field',f.coordinates,'return_address',f.buoy,'station_present',b.id IS NOT NULL)
                FROM s001_salvage_fields f LEFT JOIN bodies b ON b.id=f.station WHERE (f.universe,f.epoch)=($1,$2) AND f.buoy IS NOT NULL ORDER BY f.wave,f.field LIMIT 1))
            FROM universes u WHERE (u.id,u.epoch)=($1,$2)").bind(u.0).bind(e.0).fetch_one(&self.pool).await?)
    }

    pub async fn advance_salvage(&self, u: UniverseId, e: Epoch) -> Result<Value> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let wave = day(&mut tx, u, e)
            .await?
            .ok_or("salvage must be installed and open")?;
        if !(0..7).contains(&wave) {
            return Err("the opening wave window has closed".into());
        }
        let players:Vec<(Uuid,Uuid)>=sqlx::query_as("SELECT m.account,m.player FROM universe_memberships m
            JOIN player_policies p ON (p.universe,p.id)=(m.universe,m.player)
            WHERE m.universe=$1 AND (p.data->>'last_presence_at')::bigint >= $3
            AND EXISTS(SELECT FROM bodies WHERE universe=$1 AND owner=m.player AND kind='Planet')
            AND NOT EXISTS(SELECT FROM bot_participation WHERE universe=$1 AND player=m.player)
            AND NOT EXISTS(SELECT FROM s001_opening_actors WHERE universe=$1 AND epoch=$2 AND player=m.player)
            AND NOT EXISTS(SELECT FROM s001_salvage_assignments WHERE (universe,epoch,sponsor,wave)=($1,$2,m.player,$4))
            ORDER BY m.player").bind(u.0).bind(e.0).bind(crate::ordering::now(&mut tx).await?-7*DAY).bind(wave)
            .fetch_all(&mut *tx).await?;
        tx.commit().await?;
        // Each placement has its own transaction. The next pass retries only
        // unassigned empires, so finish independent work before reporting failure.
        let mut first_failure = None;
        for (account, player) in players {
            if let Err(error) = self
                .salvage_wave(
                    Binding {
                        universe: u,
                        epoch: e,
                        account: AccountId(account),
                        player: PlayerId(player),
                    },
                    wave,
                    false,
                )
                .await
            {
                first_failure.get_or_insert(error);
            }
        }
        // Poll ordinary order admission on its own task, outside the world-edit stack.
        let controller = self.clone();
        tokio::spawn(async move {
            let tender = controller.advance_tender(u, e).await;
            controller.signal_observers(u, e).await?;
            tender
        })
        .await??;
        if let Some(error) = first_failure {
            return Err(error);
        }
        self.salvage_status(u, e).await
    }

    pub(crate) async fn claim_salvage(&self, b: Binding) -> Result<()> {
        let mut tx = self.begin_tx(&self.pool).await?;
        crate::binding::check_read(&mut tx, b).await?;
        if sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT FROM s001_salvage_relief WHERE (universe,epoch,player)=($1,$2,$3))")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).fetch_one(&mut *tx).await? { return Ok(()) }
        let wave = day(&mut tx, b.universe, b.epoch)
            .await?
            .ok_or("salvage is closed")?;
        tx.commit().await?;
        self.salvage_wave(b, wave, true).await?;
        Ok(())
    }

    async fn salvage_wave(&self, b: Binding, wave: i32, relief: bool) -> Result<Value> {
        let operation = derived_id(
            InputId(b.epoch.0),
            &format!("salvage:{}:{wave}:{relief}", b.player),
        );
        loop {
            if !relief {
                Box::pin(self.drain_world(b.universe)).await?;
            }
            let mut tx = self.begin_unlocked(&self.pool).await?;
            crate::pools::world_edit_gate(&mut tx, true).await?;
            crate::binding::check_read(&mut tx, b).await?;
            let at = crate::ordering::now(&mut tx).await?;
            if sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT FROM pending_inputs WHERE universe=$1 AND at_ms<=$2)",
            )
            .bind(b.universe.0)
            .bind(at)
            .fetch_one(&mut *tx)
            .await?
            {
                tx.rollback().await?;
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                continue;
            }
            let rules = crate::facts::rules(&mut tx, b.universe).await?;
            crate::world_edit::fence_world_edits(&mut tx, b.universe, at).await?;
            let input = OrderedInput {
                schema_version: 4,
                protocol: 4,
                id: InputId(operation),
                universe: b.universe,
                epoch: b.epoch,
                actor: Actor::Scheduler,
                at,
                phase: 1,
                sequence: crate::ordering::next_sequence(&mut tx, b.universe).await?,
                profile_hash: rules.hash.clone(),
                payload: Input::Command(Command::RecallFleet {
                    fleet: FleetId::default(),
                }),
            };
            let result = Box::pin(self.seed_s001_player(
                &mut tx,
                &rules,
                &input,
                Selection {
                    binding: b,
                    wave,
                    relief,
                },
            ))
            .await?;
            tx.commit().await?;
            return Ok(result);
        }
    }

    async fn seed_s001_player(
        &self,
        tx: &mut Tx<'_>,
        rules: &Ruleset,
        i: &OrderedInput,
        selection: Selection,
    ) -> Result<Value> {
        let b = selection.binding;
        if (i.universe, i.epoch) != (b.universe, b.epoch)
            || !(0..7).contains(&selection.wave)
            || day(tx, i.universe, i.epoch).await? != Some(selection.wave)
        {
            return Err("opening wave is unavailable".into());
        }
        crate::binding::check_read(tx, b).await?;
        if selection.relief {
            crate::binding::require_gameplay(tx, b.universe, b.player).await?
        }
        let human:bool=sqlx::query_scalar("SELECT NOT EXISTS(SELECT FROM bot_participation WHERE universe=$1 AND player=$3)
            AND NOT EXISTS(SELECT FROM s001_opening_actors WHERE universe=$1 AND epoch=$2 AND player=$3)")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).fetch_one(&mut **tx).await?;
        if !human {
            return Err("relief is for human empires".into());
        }
        let (home_id,home,user):(Uuid,Value,String)=sqlx::query_as("SELECT b.id,jsonb_build_object('galaxy',b.galaxy,'system',b.system,'position',b.position),a.name
            FROM bodies b JOIN accounts a ON a.id=$3 WHERE b.universe=$1 AND b.owner=$2 AND b.kind='Planet' ORDER BY b.galaxy,b.system,b.position LIMIT 1")
            .bind(b.universe.0).bind(b.player.0).bind(b.account.0).fetch_one(&mut **tx).await?;
        let home: Coordinates = serde_json::from_value(home)?;
        if selection.relief {
            let inserted = sqlx::query(
                "INSERT INTO s001_salvage_relief VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING",
            )
            .bind(b.universe.0)
            .bind(b.epoch.0)
            .bind(b.player.0)
            .bind(home_id)
            .bind(i.id.0)
            .bind(i.at)
            .execute(&mut **tx)
            .await?;
            if inserted.rows_affected() == 1 {
                edit(tx,rules,i,"relief",json!({"op":"give","user":user,"planet":coordinate_label(home),
                    "ships":{"EspionageProbe":3,"Recycler":2,"SmallCargo":2},"resources":{"deuterium":5000}})).await?;
                // A public starter can be cleared between assignment and the captain's first claim.
                let cleared:Option<Value>=sqlx::query_scalar("SELECT f.coordinates FROM s001_salvage_assignments x JOIN s001_salvage_fields f USING(universe,epoch,field)
                    JOIN debris_fields d ON d.id=x.field WHERE (x.universe,x.epoch,x.sponsor,x.wave,x.tier)=($1,$2,$3,$4,'starter') AND NOT s001_salvage_visible(d.data)")
                    .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(selection.wave).fetch_optional(&mut **tx).await?;
                if let Some(cleared) = cleared {
                    deposit(
                        tx,
                        rules,
                        i,
                        "relief-debris",
                        &user,
                        serde_json::from_value(cleared.clone())?,
                        false,
                    )
                    .await?;
                    sqlx::query("UPDATE s001_salvage_fields f SET generation=(d.data->>'generation')::bigint FROM debris_fields d
                        WHERE f.universe=$1 AND f.epoch=$2 AND f.field=d.id AND f.coordinates=$3")
                        .bind(b.universe.0).bind(b.epoch.0).bind(&cleared).execute(&mut **tx).await?;
                }
            }
        }
        let seeded:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM s001_salvage_assignments WHERE (universe,epoch,sponsor,wave)=($1,$2,$3,$4))")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(selection.wave).fetch_one(&mut **tx).await?;
        if seeded {
            return Ok(json!({"seeded":false}));
        }
        let (sons,vigil):(String,Uuid)=sqlx::query_as("SELECT a.name,v.vigil FROM s001_opening_bell v JOIN universe_memberships m ON (m.universe,m.player)=(v.universe,v.recruiter)
            JOIN accounts a ON a.id=m.account JOIN alliance_memberships am ON (am.universe,am.epoch,am.player,am.alliance)=(v.universe,v.epoch,v.recruiter,v.alliance)
            WHERE (v.universe,v.epoch)=($1,$2)").bind(b.universe.0).bind(b.epoch.0).fetch_optional(&mut **tx).await?.ok_or("Sons faction must be provisioned first")?;
        if sqlx::query(
            "INSERT INTO s001_salvage_supply(universe,epoch) VALUES($1,$2) ON CONFLICT DO NOTHING",
        )
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .execute(&mut **tx)
        .await?
        .rows_affected()
            == 1
        {
            let coordinates:Value=sqlx::query_scalar("SELECT jsonb_build_object('galaxy',galaxy,'system',system,'position',position) FROM bodies WHERE universe=$1 AND id=$2")
                .bind(b.universe.0).bind(vigil).fetch_one(&mut **tx).await?;
            edit(tx,rules,i,"tender-reserve",json!({"op":"give","user":sons,"planet":coordinate_label(serde_json::from_value(coordinates)?),
                "ships":{"SmallCargo":2,"LightFighter":2},"resources":{"metal":25000,"crystal":20000,"deuterium":35000}})).await?;
        }
        let max = rules
            .artifact
            .universe
            .as_ref()
            .ok_or("missing topology")?
            .systems_per_galaxy;
        let rows: Vec<Value> =
            sqlx::query_scalar("SELECT data->'coordinates' FROM debris_fields WHERE universe=$1 AND (data->'coordinates'->>'galaxy')::int=$2 AND abs((data->'coordinates'->>'system')::int-$3)<=10")
                .bind(b.universe.0).bind(home.galaxy as i32).bind(home.system as i32)
                .fetch_all(&mut **tx)
                .await?;
        let occupied = rows
            .into_iter()
            .map(serde_json::from_value)
            .collect::<std::result::Result<BTreeSet<Coordinates>, _>>()?;
        let starter =
            nearby(home, max, 0..=1, &occupied, 4..=15, true).ok_or("no free starter field")?;
        let rich = nearby(home, max, 5..=10, &occupied, 1..=3, true).ok_or("no free rich field")?;
        let (station, buoy) = self
            .salvage_station(tx, rules, i, starter, max, &sons)
            .await?;
        for (tier, coord) in [("starter", starter), ("rich", rich)] {
            deposit(tx, rules, i, tier, &user, coord, tier == "rich").await?;
            let (field,generation):(Uuid,i64)=sqlx::query_as("SELECT id,(data->>'generation')::bigint FROM debris_fields WHERE universe=$1 AND data->'coordinates'=$2 ORDER BY id LIMIT 1")
                .bind(b.universe.0).bind(json!(coord)).fetch_one(&mut **tx).await?;
            sqlx::query("INSERT INTO s001_salvage_fields VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT(universe,epoch,field) DO UPDATE SET generation=EXCLUDED.generation")
                .bind(b.universe.0)
                .bind(b.epoch.0)
                .bind(field)
                .bind(b.player.0)
                .bind(selection.wave)
                .bind(tier)
                .bind(json!(coord))
                .bind((tier == "starter").then_some(station))
                .bind((tier == "starter").then_some(&buoy)).bind(generation)
                .execute(&mut **tx)
                .await?;
            sqlx::query("INSERT INTO s001_salvage_assignments VALUES($1,$2,$3,$4,$5,$6)")
                .bind(b.universe.0)
                .bind(b.epoch.0)
                .bind(b.player.0)
                .bind(selection.wave)
                .bind(tier)
                .bind(field)
                .execute(&mut **tx)
                .await?;
        }
        Ok(json!({"starter":starter,"rich":rich,"station":buoy}))
    }

    async fn salvage_station(
        &self,
        tx: &mut Tx<'_>,
        rules: &Ruleset,
        i: &OrderedInput,
        field: Coordinates,
        max: u32,
        sons: &str,
    ) -> Result<(Uuid, Value)> {
        let existing:Option<(Uuid,Value)>=sqlx::query_as("SELECT b.id,jsonb_build_object('name',b.name,'coordinates',jsonb_build_object('galaxy',b.galaxy,'system',b.system,'position',b.position))
            FROM s001_salvage_stations st JOIN bodies b ON b.id=st.body JOIN s001_opening_actors a ON (a.universe,a.epoch,a.player)=(st.universe,st.epoch,b.owner)
            WHERE (st.universe,st.epoch)=($1,$2) AND a.role='recruiter' AND b.galaxy=$3 AND abs(b.system-$4)<=2 ORDER BY abs(b.system-$4),b.position LIMIT 1")
            .bind(i.universe.0).bind(i.epoch.0).bind(field.galaxy as i32).bind(field.system as i32).fetch_optional(&mut **tx).await?;
        if let Some(pair) = existing {
            return Ok(pair);
        }
        let rows:Vec<(i32,i32)>=sqlx::query_as("SELECT system,position FROM bodies WHERE universe=$1 AND galaxy=$2 AND kind='Planet'
            UNION SELECT (data->'coordinates'->>'system')::integer,(data->'coordinates'->>'position')::integer FROM planet_abandonments
            WHERE universe=$1 AND (data->'coordinates'->>'galaxy')::integer=$2 AND NOT (data->>'released')::boolean")
            .bind(i.universe.0).bind(field.galaxy as i32).fetch_all(&mut **tx).await?;
        let taken = rows
            .into_iter()
            .map(|(s, p)| Coordinates {
                system: s as u32,
                position: p as u32,
                ..field
            })
            .collect();
        let coord =
            nearby(field, max, 0..=2, &taken, 4..=12, false).ok_or("no free nearby station")?;
        let label = coordinate_label(coord);
        let name = format!("Cinder Station {}", coord.system);
        let step = edit(
            tx,
            rules,
            i,
            "station",
            json!({"op":"s001-station","user":sons,"planet":label,"name":name}),
        )
        .await?;
        let body = derived_id(step, "colony:0");
        edit(tx,rules,i,"garrison",json!({"op":"give","user":sons,"planet":label,
            "ships":{"LightFighter":2},"resources":{"metal":12000,"crystal":6000,"deuterium":14000}})).await?;
        sqlx::query("INSERT INTO s001_salvage_stations VALUES($1,$2,$3)")
            .bind(i.universe.0)
            .bind(i.epoch.0)
            .bind(body)
            .execute(&mut **tx)
            .await?;
        Ok((body, json!({"name":name,"coordinates":coord})))
    }
}

impl PgStore {
    pub async fn advance_installed_salvage(&self) -> Result<()> {
        let open:Vec<(Uuid,Uuid)>=sqlx::query_as("SELECT s.universe,s.epoch FROM s001_salvage s JOIN s001_opening o USING(universe,epoch)
            WHERE s001_opening_beat(s.universe,s.epoch)='salvage' AND s001_opening_now(o.rehearsal_ms)<o.salvage_ms+604800000")
            .fetch_all(&self.pool).await?;
        for (u, e) in open {
            self.advance_salvage(UniverseId(u), Epoch(e)).await?;
        }
        Ok(())
    }
}
