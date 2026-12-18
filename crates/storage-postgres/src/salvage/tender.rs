use super::*;
use crate::{PgStore, opening_bell::BellOrder};
use orbit_application::{ReceiptStatus, WorldEditError};
use uuid::Uuid;

impl PgStore {
    /// Every eight hours, the next staffed station gets one paid shipment from Vigil.
    /// Keep the selected target and order identity through worker races and restarts.
    pub(super) async fn advance_tender(
        &self,
        u: UniverseId,
        e: Epoch,
    ) -> Result<(), WorldEditError> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let phase:Option<i32>=sqlx::query_scalar("SELECT ((s001_opening_now(o.rehearsal_ms)-o.salvage_ms)/28800000)::int FROM s001_salvage s JOIN s001_opening o USING(universe,epoch)
            WHERE (s.universe,s.epoch)=($1,$2) AND s001_opening_beat($1,$2)='salvage'")
            .bind(u.0).bind(e.0).fetch_optional(&mut *tx).await?;
        let Some(phase) = phase.filter(|v| (0..21).contains(v)) else {
            return Ok(());
        };
        let source = derived_id(InputId(e.0), &format!("sons-salvage-tender:{phase}"));
        sqlx::query("INSERT INTO s001_salvage_runs(universe,epoch,shift,source,origin,destination,owner)
            SELECT v.universe,v.epoch,$3,$4,v.vigil,st.body,v.recruiter FROM s001_opening_bell v
            JOIN s001_salvage_stations st USING(universe,epoch) JOIN bodies b ON (b.id,b.owner)=(st.body,v.recruiter)
            WHERE (v.universe,v.epoch)=($1,$2) ORDER BY md5(st.body::text || $3::text) LIMIT 1 ON CONFLICT DO NOTHING")
            .bind(u.0).bind(e.0).bind(phase).bind(source).execute(&mut *tx).await?;
        let run: Option<(Uuid, Uuid, Uuid)> = sqlx::query_as(
            "SELECT owner,origin,destination FROM s001_salvage_runs
            WHERE (universe,epoch,shift)=($1,$2,$3) AND fleet IS NULL AND NOT rejected",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(phase)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        let Some((owner, origin, target)) = run else {
            return Ok(());
        };
        let owner = PlayerId(owner);
        let intent = FleetIntent {
            origin: BodyId(origin),
            destination: MissionDestination::Body {
                id: BodyId(target),
                expected_kind: BodyKind::Planet,
                expected_owner: owner,
            },
            mission: Mission::Transport,
            ships: [ShipType::SmallCargo, ShipType::LightFighter]
                .into_iter()
                .map(|ship_type| ManifestStack {
                    ship_type,
                    count: 1,
                    owner,
                })
                .collect(),
            cargo: Resources::from_values([1000 * SCALE, 800 * SCALE, 1200 * SCALE]),
            speed_percent: 100,
            hold_hours: None,
            keel_defenses: false,
            cargo_fill: None,
            attack_group: None,
        };
        let receipt = self
            .opening_order(u, e, "recruiter", source, BellOrder::Launch { intent })
            .await?;
        let fleet = match receipt.status {
            ReceiptStatus::Pending => return Ok(()),
            ReceiptStatus::Rejected { .. } => None,
            ReceiptStatus::Committed { result_ids, .. } => Some(
                result_ids
                    .first()
                    .ok_or("tender is missing its fleet")?
                    .parse::<Uuid>()?,
            ),
        };
        sqlx::query("UPDATE s001_salvage_runs SET fleet=$2,rejected=$2 IS NULL WHERE source=$1 AND fleet IS NULL")
            .bind(source).bind(fleet).execute(&self.pool).await?;
        Ok(())
    }
}
