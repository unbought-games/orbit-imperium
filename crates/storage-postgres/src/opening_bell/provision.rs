//! One existing-world transaction. Replays never replace assets lost after the reveal.
use super::*;
use crate::ordering::{Tx, next_sequence};
use orbit_engine::world_edit::{coordinate_label, edit_owned_body};

impl PgStore {
    pub(super) async fn provision_bell(&self, u: UniverseId, epoch: Epoch) -> Result<()> {
        // Due game inputs stay with the normal worker. Wait for the next tick
        // if any precede this edit under the exclusive fence.
        let mut tx = self.begin_unlocked(&self.pool).await?;
        crate::pools::world_edit_gate(&mut tx, true).await?;
        if !enabled(&mut tx, u, epoch).await?
            || sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT FROM s001_opening_bell WHERE (universe,epoch)=($1,$2))",
            )
            .bind(u.0)
            .bind(epoch.0)
            .fetch_one(&mut *tx)
            .await?
        {
            return Ok(());
        }
        let at = crate::ordering::now(&mut tx).await?;
        if sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT FROM pending_inputs WHERE universe=$1 AND at_ms <= $2)",
        )
        .bind(u.0)
        .bind(at)
        .fetch_one(&mut *tx)
        .await?
        {
            return Ok(());
        }
        let rules = crate::facts::rules(&mut tx, u).await?;
        if !phalanx_enabled(&rules) || !rules.artifact.world.as_ref().is_some_and(|w| w.moons) {
            return Err("active rules must support moons and paid phalanx scans".into());
        }
        let tern = actor(&mut tx, u, epoch, "tern").await?;
        let (origin, origin_system): (Uuid,i32) = sqlx::query_as("SELECT id,system FROM bodies WHERE universe=$1 AND owner=$2 AND kind='Planet' AND galaxy=1 ORDER BY id LIMIT 1")
            .bind(u.0).bind(tern.player.0).fetch_one(&mut *tx).await?;
        let (port,port_owner): (Uuid,Uuid) = sqlx::query_as(
            "SELECT b.id,b.owner FROM bodies b JOIN player_policies p ON (p.universe,p.id)=(b.universe,b.owner)
             WHERE b.universe=$1 AND b.kind='Planet' AND b.galaxy=1 AND b.owner<>$2
             AND p.data->'vacation'='false'::jsonb AND p.data->>'lifecycle'='Active'
             ORDER BY abs(b.system-$3), b.position,b.id LIMIT 1"
        ).bind(u.0).bind(tern.player.0).bind(origin_system).fetch_optional(&mut *tx).await?
            .ok_or("no eligible foreign docking planet in Galaxy 1")?;
        crate::world_edit::fence_world_edits(&mut tx, u, at).await?;
        let systems = rules
            .artifact
            .universe
            .as_ref()
            .ok_or("missing topology")?
            .systems_per_galaxy
            .min(100) as i32;
        let (system,position): (i32,i32) = sqlx::query_as(
            "SELECT s,p FROM generate_series(1,$2) s CROSS JOIN generate_series(4,12) p
             WHERE NOT EXISTS(SELECT FROM bodies b WHERE b.universe=$1 AND (b.galaxy,b.system,b.position)=(1,s,p))
             AND NOT EXISTS(SELECT FROM planet_abandonments a WHERE a.universe=$1 AND a.data->'released'='false'::jsonb
               AND a.data->'coordinates'=jsonb_build_object('galaxy',1,'system',s,'position',p))
             ORDER BY abs(s-50),abs(p-8),s,p LIMIT 1"
        ).bind(u.0).bind(systems).fetch_optional(&mut *tx).await?.ok_or("Galaxy 1 has no open homeworld slot")?;
        let coordinates = Coordinates {
            galaxy: 1,
            system: system as u32,
            position: position as u32,
        };
        let mut i = OrderedInput {
            schema_version: 4,
            protocol: 4,
            id: InputId(Uuid::new_v4()),
            universe: u,
            epoch,
            actor: Actor::Scheduler,
            at,
            phase: 1,
            sequence: next_sequence(&mut tx, u).await?,
            profile_hash: rules.hash.clone(),
            payload: Input::Command(Command::RecallFleet {
                fleet: FleetId::default(),
            }),
        };
        let actor_name:String=sqlx::query_scalar("SELECT label FROM generate_series(0,(SELECT count(*)::int FROM accounts WHERE name LIKE 'Sons Recruiter%')) n
            CROSS JOIN LATERAL (SELECT CASE WHEN n=0 THEN 'Sons Recruiter' ELSE 'Sons Recruiter '||n END AS label) names
            WHERE NOT EXISTS(SELECT FROM accounts WHERE name=label) ORDER BY n LIMIT 1").fetch_one(&mut *tx).await?;
        let member = crate::world_edit::players::add_member(
            &mut tx,
            &i,
            &rules,
            &WorldEdit {
                op: "add-player".into(),
                user: Some(actor_name),
                planet: Some(coordinate_label(coordinates)),
                ..Default::default()
            },
            true,
        )
        .await?;
        let recruiter: PlayerId = serde_json::from_value(member["player"].clone())?;
        let vigil: BodyId = serde_json::from_value(member["body"].clone())?;
        sqlx::query("INSERT INTO s001_opening_actors(universe,epoch,role,player) VALUES($1,$2,'recruiter',$3)")
            .bind(u.0).bind(epoch.0).bind(recruiter.0).execute(&mut *tx).await?;
        let sons = actor(&mut tx, u, epoch, "recruiter").await?;
        let alliance = Uuid::new_v4();
        // The display name and tag are independent unique keys. Keep each
        // preferred value when available and never adopt an existing alliance.
        let (name,tag):(String,String)=sqlx::query_as("WITH candidates AS (
                SELECT n,CASE WHEN n=0 THEN 'Sons of the Last Sun' ELSE 'Sons of the Last Sun (Vigil '||n||')' END AS name,
                       CASE WHEN n=0 THEN 'SONS' ELSE 'SUN'||upper(to_hex(n)) END AS tag
                FROM generate_series(0,(SELECT count(*)::int FROM alliances WHERE (universe,epoch)=($1,$2))) n)
            SELECT (SELECT c.name FROM candidates c WHERE NOT EXISTS(SELECT FROM alliances a WHERE (a.universe,a.epoch)=($1,$2) AND lower(a.name)=lower(c.name)) ORDER BY n LIMIT 1),
                   (SELECT c.tag FROM candidates c WHERE NOT EXISTS(SELECT FROM alliances a WHERE (a.universe,a.epoch)=($1,$2) AND lower(a.tag)=lower(c.tag)) ORDER BY n LIMIT 1)")
            .bind(u.0).bind(epoch.0).fetch_one(&mut *tx).await?;
        let mut faction = orbit_engine::alliances::AllianceState::create(
            alliance,
            recruiter,
            name,
            tag,
            at,
            [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()],
        )
        .map_err(|e| format!("could not establish Sons alliance: {e:?}"))?;
        faction.public_text = format!(
            "Vigil [{}]. The Bell orbits here. Sensor Phalanx, level 10. We heard you from here.",
            coordinate_label(coordinates)
        );
        crate::alliances::persistence::history(
            &mut tx,
            sons,
            None,
            Some(&faction),
            at,
            i.id.0,
            None,
        )
        .await?;
        crate::alliances::persistence::save(&mut tx, sons, &faction).await?;
        let mut facts = crate::world::load_selected(
            &mut tx,
            u,
            epoch,
            &rules,
            &i.payload,
            None,
            crate::scoped_facts::Selection {
                owners: [recruiter, tern.player].into(),
                ..Default::default()
            },
        )
        .await?;
        let change = orbit_engine::world_edit::install_moon(&facts, &i, &rules, vigil, 8366)?;
        let bell = BodyId(derived_id(i.id, "moon:0"));
        persist(&mut tx, &i, &rules, &mut facts, &change).await?;
        for (owner, body, edit) in [
            (
                recruiter,
                vigil,
                json!({"op":"set","name":"Vigil","ships":{"Battleship":24,"Cruiser":48,"EspionageProbe":12},
             "research":{"CombustionDrive":6,"ImpulseDrive":6,"HyperspaceDrive":6,"ComputerTechnology":8,"EspionageTechnology":6},
             "resources":{"deuterium":320000,"metal":80000,"crystal":40000}}),
            ),
            (
                recruiter,
                bell,
                json!({"op":"set","name":"the Bell","buildings":{"LunarBase":6,"SensorPhalanx":10},
              "ships":{"Cruiser":24,"Battleship":12},"resources":{"deuterium":250000}}),
            ),
            (
                tern.player,
                BodyId(origin),
                json!({"op":"give","ships":{"SmallCargo":3},"resources":{"deuterium":25000,"metal":100},"research":{"CombustionDrive":4}}),
            ),
        ] {
            i.id = InputId(Uuid::new_v4());
            i.sequence = next_sequence(&mut tx, u).await?;
            let change = edit_owned_body(
                &facts,
                &rules,
                &i,
                &serde_json::from_value(edit)?,
                owner,
                body,
            )?;
            persist(&mut tx, &i, &rules, &mut facts, &change).await?;
        }
        sqlx::query("INSERT INTO s001_opening_bell(universe,epoch,recruiter,alliance,vigil,bell,tern_origin,port,port_owner,coordinates) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
            .bind(u.0).bind(epoch.0).bind(recruiter.0).bind(alliance).bind(vigil.0).bind(bell.0).bind(origin).bind(port).bind(port_owner).bind(sqlx::types::Json(coordinates)).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
}

async fn persist(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    r: &Ruleset,
    state: &mut GameState,
    change: &ChangeSet,
) -> Result<()> {
    crate::commit::persist_changes(tx, i, state, r, change, None).await?;
    crate::updates::append_updates(tx, i, None, &change.affected_viewers).await?;
    change.apply_to(state)?;
    Ok(())
}
