use super::*;
use crate::salvage::seed::edit;
use orbit_engine::world_edit::coordinate_label;

// Two new addresses. Never add anything to a previously scouted world.

impl PgStore {
    pub(super) async fn stage_array(&self, b: Binding) -> Result<()> {
        let (u, e) = (b.universe, b.epoch);
        let mut tx = self.begin_unlocked(&self.pool).await?;
        crate::pools::world_edit_gate(&mut tx, true).await?;
        let at = now(&mut tx).await?;
        let setup: Option<(String, Value, i64)> = sqlx::query_as(
            "SELECT a.name,l.formation,l.patrol FROM s001_lighthouse l JOIN accounts a ON a.id=$3
 WHERE (universe,epoch)=($1,$2) AND base IS NULL AND s001_lighthouse_active($1,$2)
 AND NOT EXISTS(SELECT FROM pending_inputs WHERE universe=$1 AND at_ms<=$4) FOR UPDATE OF l",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(b.account.0)
        .bind(at)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((user, formation, patrol)) = setup else {
            return Ok(());
        };
        opening_bell::authorize_order(&mut tx, b, "recruiter").await?;
        let rules = crate::facts::rules(&mut tx, u).await?;
        crate::world_edit::fence_world_edits(&mut tx, u, at).await?;
        let coords:Vec<Value>=sqlx::query_scalar("WITH slots AS (SELECT s,pos,jsonb_build_object('galaxy',1,'system',s,'position',pos) coord FROM generate_series(1,100) s CROSS JOIN generate_series(4,12) pos)
 SELECT coord FROM slots WHERE NOT EXISTS(SELECT FROM bodies WHERE universe=$1 AND (galaxy,system,position)=(1,s,pos))
 AND NOT EXISTS(SELECT FROM planet_abandonments WHERE universe=$1 AND data->'released'='false'::jsonb AND data->'coordinates'=coord)
 AND NOT EXISTS(SELECT FROM mission_fleets WHERE universe=$1 AND data->>'leg'='Outbound' AND data->'destination_coordinates'=coord)
 AND NOT EXISTS(SELECT FROM debris_fields WHERE universe=$1 AND data->'coordinates'=coord AND data->'marker_present'='true'::jsonb)
 ORDER BY abs(s-50),abs(pos-8),s,pos LIMIT 2").bind(u.0).fetch_all(&mut *tx).await?;
        let [base, reserve] = coords.as_slice() else {
            return Err("two free slots required".into());
        };
        let label = coordinate_label(serde_json::from_value(base.clone())?);
        let relief = coordinate_label(serde_json::from_value(reserve.clone())?);
        let i = OrderedInput {
            schema_version: 4,
            protocol: 4,
            id: InputId(derived_id(InputId(e.0), "lighthouse:install")),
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
        let step = Box::pin(edit(
            &mut tx,
            &rules,
            &i,
            "roadstead",
            json!({"op":"s001-station","user":user,"name":"Red Anchorage","planet":label}),
        ))
        .await?;
        let id = derived_id(step, "colony:0");
        Box::pin(edit(
            &mut tx,
            &rules,
            &i,
            "flotilla",
            json!({"op":"give","user":user,"planet":label,"ships":formation}),
        ))
        .await?;
        let second = Box::pin(edit(
            &mut tx,
            &rules,
            &i,
            "relief",
            json!({"op":"s001-station","user":user,"name":"Last Light","planet":relief}),
        ))
        .await?;
        // The watch has a separate, finite stock and can never send a reinforcement.
        Box::pin(edit(&mut tx,&rules,&i,"patrol",json!({"op":"give","user":user,"planet":relief,
            "ships":{"Battleship":patrol,"Cruiser":patrol/2,"EspionageProbe":1600,"LargeCargo":8},"resources":{"deuterium":800000}}))).await?;
        sqlx::query("UPDATE s001_lighthouse SET base=$3,outpost=$4 WHERE (universe,epoch)=($1,$2)")
            .bind(u.0)
            .bind(e.0)
            .bind(id)
            .bind(derived_id(second, "colony:0"))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
