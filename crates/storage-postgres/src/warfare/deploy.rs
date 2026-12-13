use super::*;
use crate::salvage::seed::edit;
use orbit_engine::world_edit::coordinate_label;

impl PgStore {
    // Install empty colonies near the outermost starter stations. Only freight
    // hulls are added at Vigil. The escort and every load come from actual stock.
    pub(super) async fn warfare_install(&self, p: Post) -> Result<()> {
        let (u, e) = (p.b.universe, p.b.epoch);
        let mut tx = self.begin_unlocked(&self.pool).await?;
        crate::pools::world_edit_gate(&mut tx, true).await?;
        let at = crate::ordering::now(&mut tx).await?;
        if sqlx::query(
            "UPDATE s001_warfare SET installed_at=$3 WHERE (universe,epoch)=($1,$2)
            AND installed_at IS NULL AND NOT stopped AND s001_warfare_active($1,$2)
            AND NOT EXISTS(SELECT FROM pending_inputs WHERE universe=$1 AND at_ms<=$3)",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(at)
        .execute(&mut *tx)
        .await?
        .rows_affected()
            == 0
        {
            return Ok(());
        }
        let rules = crate::facts::rules(&mut tx, u).await?;
        crate::world_edit::fence_world_edits(&mut tx, u, at).await?;
        let i = OrderedInput {
            schema_version: 4,
            protocol: 4,
            id: InputId(p.key("install")),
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
        let (user,home):(String,Value)=sqlx::query_as("SELECT a.name,v.coordinates FROM s001_opening_bell v JOIN universe_memberships m ON (v.universe,v.recruiter)=(m.universe,m.player)
            JOIN accounts a ON a.id=m.account WHERE (v.universe,v.epoch)=($1,$2)").bind(u.0).bind(e.0).fetch_one(&mut *tx).await?;
        let max = rules
            .artifact
            .universe
            .as_ref()
            .ok_or("missing universe")?
            .systems_per_galaxy
            .min(100);
        for (name, edge) in [("Ember Depot", 1), ("Ash Depot", max as i32)] {
            let coord:Option<Value>=sqlx::query_scalar("WITH anchor AS (SELECT b.system FROM s001_salvage_stations st JOIN bodies b ON b.id=st.body
                WHERE (st.universe,st.epoch)=($1,$2) AND b.galaxy=1 ORDER BY abs(b.system-$3) LIMIT 1)
                SELECT jsonb_build_object('galaxy',1,'system',s,'position',pos)
                FROM generate_series(1,$4) s CROSS JOIN generate_series(4,12) pos
                WHERE NOT EXISTS(SELECT FROM bodies b WHERE b.universe=$1 AND (b.galaxy,b.system,b.position)=(1,s,pos))
                AND NOT EXISTS(SELECT FROM planet_abandonments a WHERE a.universe=$1 AND a.data->'released'='false'::jsonb
                AND a.data->'coordinates'=jsonb_build_object('galaxy',1,'system',s,'position',pos))
                ORDER BY abs(s-coalesce((SELECT system FROM anchor),$3)),abs(pos-8),s,pos LIMIT 1")
                .bind(u.0).bind(e.0).bind(edge).bind(max as i32).fetch_optional(&mut *tx).await?;
            let Some(c) = coord else { continue };
            let step=edit(&mut tx,&rules,&i,name,json!({"op":"s001-station","user":user,"name":name,"planet":coordinate_label(serde_json::from_value(c)?)})).await?;
            sqlx::query("INSERT INTO s001_warfare_depots VALUES($1,$2,$3)")
                .bind(u.0)
                .bind(e.0)
                .bind(derived_id(step, "colony:0"))
                .execute(&mut *tx)
                .await?;
        }
        edit(&mut tx,&rules,&i,"freighters",json!({"op":"give","user":user,"planet":coordinate_label(serde_json::from_value(home)?),"ships":{"LargeCargo":14}})).await?;
        tx.commit().await?;
        Ok(())
    }
}
