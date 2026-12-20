use super::*;
use orbit_engine::world_edit::{coordinate_label, edit_owned_body};
type Result<T> = std::result::Result<T, WorldEditError>;

impl PgStore {
    pub async fn keel_schedule(&self, u: UniverseId, e: Epoch, at: i64) -> Result<()> {
        let result=sqlx::query("INSERT INTO s001_keel_schedule(universe,epoch,preview_at)
            SELECT id,epoch,$3 FROM universes WHERE (id,epoch)=($1,$2)
            ON CONFLICT(universe,epoch) DO UPDATE SET preview_at=$3 WHERE s001_keel_schedule.preview_at=$3")
            .bind(u.0).bind(e.0).bind(at).execute(&self.pool).await?;
        if result.rows_affected() != 1 {
            return Err("wrong epoch or different preview already scheduled".into());
        }
        Ok(())
    }
    pub async fn keel_bill(&self, u: UniverseId, e: Epoch, bill: Resources) -> Result<()> {
        if bill.values().iter().any(|n| !(1..=200_000_000).contains(n)) {
            return Err("each resource must fit the calibrated storage (1 to 200 million)".into());
        }
        let n = sqlx::query(
            "UPDATE s001_keel k SET bill=$3 FROM universes u WHERE (k.universe,k.epoch)=($1,$2)
            AND (u.id,u.epoch)=(k.universe,k.epoch) AND (k.bill IS NULL OR k.bill=$3)
            AND NOT EXISTS(SELECT FROM jsonb_each_text(s001_ark_capacity($3)) WHERE value::bigint>200000000)",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(json!(bill))
        .execute(&self.pool)
        .await?;
        if n.rows_affected() != 1 {
            return Err("check site and fixed bill, including four extra banks per crystal and fuel hold within 200 million".into());
        }
        Ok(())
    }
    pub async fn keel_freight(&self, u: UniverseId, e: Epoch, at: i64) -> Result<()> {
        let n=sqlx::query("UPDATE s001_keel_schedule s SET freight_at=$3 FROM s001_keel_gate g
            WHERE (s.universe,s.epoch)=($1,$2) AND (s.universe,s.epoch)=(g.universe,g.epoch)
            AND g.visible AND g.commitment IS NOT NULL AND (s.freight_at IS NULL OR s.freight_at=$3)
            AND EXISTS(SELECT FROM s001_keel_publication p WHERE (p.universe,p.epoch)=($1,$2) AND p.published_at<=$3)")
            .bind(u.0).bind(e.0).bind(at).execute(&self.pool).await?;
        if n.rows_affected() != 1 {
            return Err("need revealed site, final bill and published odds and commitment before scheduling freight".into());
        }
        Ok(())
    }
    pub async fn keel_pause(&self, u: UniverseId, e: Epoch, paused: bool) -> Result<()> {
        if sqlx::query("UPDATE s001_keel_schedule s SET paused=$3 FROM universes u WHERE (s.universe,s.epoch)=($1,$2)
            AND (u.id,u.epoch)=(s.universe,s.epoch)").bind(u.0).bind(e.0).bind(paused).execute(&self.pool).await?.rows_affected()!=1{
            return Err("no schedule for current epoch".into())
        }
        Ok(())
    }
    pub async fn keel_status(&self, u: UniverseId, e: Epoch) -> Result<Value> {
        Ok(sqlx::query_scalar("SELECT to_jsonb(s)||jsonb_build_object('yard',to_jsonb(k),'coordinates',jsonb_build_array(b.galaxy,b.system,b.position))
            FROM s001_keel_schedule s JOIN universes u ON (u.id,u.epoch)=(s.universe,s.epoch)
            LEFT JOIN s001_keel_stock k ON (k.universe,k.epoch)=(s.universe,s.epoch) LEFT JOIN bodies b ON b.id=k.planet WHERE (s.universe,s.epoch)=($1,$2)")
            .bind(u.0).bind(e.0).fetch_optional(&self.pool).await?.unwrap_or(Value::Null))
    }
    pub async fn keel_work(&self) -> Result<()> {
        let jobs:Vec<(Uuid,Uuid)>=sqlx::query_as("SELECT s.universe,s.epoch FROM s001_keel_schedule s JOIN s001_opening o USING(universe,epoch)
            JOIN universes u ON (u.id,u.epoch)=(s.universe,s.epoch) WHERE s001_opening_now(o.rehearsal_ms)>=s.preview_at ORDER BY s.preview_at,s.universe")
            .fetch_all(&self.pool).await?;
        // Run every due universe, retaining the first failure for the worker log.
        let mut result = Ok(());
        for (u, e) in jobs {
            result = result.and(self.keel_advance(UniverseId(u), Epoch(e)).await);
        }
        result
    }
    pub async fn keel_advance(&self, u: UniverseId, e: Epoch) -> Result<()> {
        self.keel_shifts(u, e, i64::MAX).await?;
        let due: Option<bool> = sqlx::query_scalar(
            "SELECT NOT EXISTS(SELECT FROM s001_keel WHERE (universe,epoch)=($1,$2))
            FROM s001_keel_schedule s JOIN s001_opening o USING(universe,epoch)
            WHERE (s.universe,s.epoch)=($1,$2) AND NOT paused AND s001_opening_beat($1,$2)='salvage'
            AND s001_opening_now(rehearsal_ms)>=preview_at",
        )
        .bind(u.0)
        .bind(e.0)
        .fetch_optional(&self.pool)
        .await?;
        match due {
            Some(true) => self.keel_site(u, e).await?,
            Some(false) => self.keel_crew(u, e).await?,
            None => {}
        }
        Ok(())
    }
    async fn keel_site(&self, u: UniverseId, e: Epoch) -> Result<()> {
        let mut tx = self.begin_unlocked(&self.pool).await?;
        crate::pools::world_edit_gate(&mut tx, true).await?;
        let at = now(&mut tx).await?;
        let Some(preview):Option<i64>=sqlx::query_scalar("SELECT preview_at FROM s001_keel_schedule s JOIN s001_opening o USING(universe,epoch)
            JOIN s001_salvage USING(universe,epoch)
            WHERE (s.universe,s.epoch)=($1,$2) AND NOT paused AND s001_opening_beat($1,$2)='salvage'
            AND s001_opening_now(rehearsal_ms)>=preview_at AND NOT EXISTS(SELECT FROM s001_keel WHERE (universe,epoch)=($1,$2))
            AND NOT EXISTS(SELECT FROM pending_inputs WHERE universe=$1 AND at_ms<=$3) FOR UPDATE OF s")
            .bind(u.0).bind(e.0).bind(at).fetch_optional(&mut *tx).await? else{return Ok(())};
        crate::world_edit::fence_world_edits(&mut tx, u, at).await?;
        let rules = crate::facts::rules(&mut tx, u).await?;
        if !holding_enabled(&rules)
            || !rules.attacks()
            || storage_capacity(16, &rules)? < 200_040_000 * SCALE
        {
            return Err("check Hold, attack and storage rules".into());
        }
        let max = rules
            .artifact
            .universe
            .as_ref()
            .ok_or("missing topology")?
            .systems_per_galaxy
            .min(100);
        let (system,position):(i32,i32)=sqlx::query_as("SELECT s,p FROM generate_series(1,$2) s CROSS JOIN generate_series(4,12) p
            WHERE NOT EXISTS(SELECT FROM bodies b WHERE b.universe=$1 AND (b.galaxy,b.system,b.position)=(1,s,p))
            AND NOT EXISTS(SELECT FROM planet_abandonments a WHERE a.universe=$1 AND a.data->'released'='false'::jsonb
                AND a.data->'coordinates'=jsonb_build_object('galaxy',1,'system',s,'position',p))
            AND NOT EXISTS(SELECT FROM mission_fleets f WHERE f.universe=$1 AND f.data->>'leg'='Outbound' AND f.data->'intent'->>'mission'='Colonize'
                AND f.data->'destination_coordinates'=jsonb_build_object('galaxy',1,'system',s,'position',p))
            ORDER BY abs(s-48),abs(p-7),s,p LIMIT 1").bind(u.0).bind(max as i32).fetch_optional(&mut *tx).await?.ok_or("no safe Galaxy 1 location")?;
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
        let crew = s001::civilian(u, e);
        let name:String=sqlx::query_scalar("SELECT label FROM generate_series(0,(SELECT count(*)::int FROM accounts WHERE name LIKE 'Keel Station Crew%')) n
            CROSS JOIN LATERAL (SELECT CASE WHEN n=0 THEN 'Keel Station Crew' ELSE 'Keel Station Crew '||n END label) names
            WHERE NOT EXISTS(SELECT FROM accounts WHERE name=label) ORDER BY n LIMIT 1").fetch_one(&mut *tx).await?;
        let member = crate::world_edit::players::add_with_identity(
            &mut tx,
            &i,
            &rules,
            &WorldEdit {
                op: "add-player".into(),
                user: Some(name),
                planet: Some(coordinate_label(coordinates)),
                ..Default::default()
            },
            Some(crew),
        )
        .await?;
        let planet: BodyId = decode(member["body"].clone())?;
        sqlx::query("INSERT INTO s001_opening_actors(universe,epoch,role,player) VALUES($1,$2,'civilian',$3)")
            .bind(u.0).bind(e.0).bind(crew.0).execute(&mut *tx).await?;
        i.id = InputId(Uuid::new_v4());
        i.sequence = crate::ordering::next_sequence(&mut tx, u).await?;
        let state = crate::world::load_selected(
            &mut tx,
            u,
            e,
            &rules,
            &i.payload,
            None,
            crate::scoped_facts::Selection {
                owners: [crew].into(),
                ..Default::default()
            },
        )
        .await?;
        let edit = serde_json::from_value(
            json!({"op":"set","name":"Keel Station","resources":{"metal":0,"crystal":0,"deuterium":0},
            "buildings":{"MetalStorage":16,"CrystalStorage":16,"DeuteriumTank":16,"Shipyard":8,"RoboticsFactory":2},
            "defenses":{"RocketLauncher":10}}),
        )?;
        let change = edit_owned_body(&state, &rules, &i, &edit, crew, planet)?;
        let body = change
            .bodies
            .iter()
            .find(|b| b.id == planet)
            .ok_or("missing yard")?;
        let terms = manufacture_terms(
            body,
            ManufacturedItem::Defense(DefenseId::RocketLauncher),
            s001::BATTERY,
            &rules,
        )?;
        crate::commit::persist_changes(&mut tx, &i, &state, &rules, &change, None).await?;
        crate::updates::append_updates(&mut tx, &i, None, &change.affected_viewers).await?;
        sqlx::query("INSERT INTO s001_keel(universe,epoch,planet,civilian,preview_at,battery,duration_ms) VALUES($1,$2,$3,$4,$5,$6,$7)")
            .bind(u.0).bind(e.0).bind(planet.0).bind(crew.0).bind(preview).bind(json!(s001::whole(terms.paid())))
            .bind(terms.duration()*s001::BATTERY).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }
}
