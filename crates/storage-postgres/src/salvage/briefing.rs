use super::*;
use crate::{PgStore, binding};
use orbit_application::SalvageAction;
use uuid::Uuid;
impl PgStore {
    pub(crate) async fn salvage_action(
        &self,
        b: Binding,
        action: SalvageAction,
    ) -> Result<Value, StoreError> {
        if matches!(action, SalvageAction::ClaimRelief) {
            self.claim_salvage(b)
                .await
                .map_err(|_| StoreError::Conflict)?;
        }
        let mut tx = if matches!(action, SalvageAction::Mobilize { .. }) {
            let mut tx = self.begin_unlocked(&self.pool).await?;
            crate::pools::world_edit_gate(&mut tx, true).await?;
            tx
        } else {
            self.begin_tx(&self.pool).await?
        };
        binding::check_read(&mut tx, b).await?;
        let sky = super::sky(&mut tx, b.universe, b.epoch)
            .await?
            .ok_or(StoreError::NotFound)?;
        if let SalvageAction::Mobilize { planet, quote } = action {
            Box::pin(crate::mobilization::install(&mut tx, b, planet, quote))
                .await
                .map_err(|_| StoreError::Conflict)?;
        } else if let SalvageAction::Referendum { round, choice } = action {
            crate::referendum::cast(&mut tx, b, round, choice).await?;
        } else if !matches!(action, SalvageAction::Briefing | SalvageAction::ClaimRelief) {
            binding::require_gameplay(&mut tx, b.universe, b.player).await?;
            super::chart::lock(&mut tx, b.universe, b.epoch).await?;
        }
        match action {
            SalvageAction::Lighthouse {
                planet,
                previous,
                order,
            } => crate::lighthouse::action(&mut tx, b, planet, previous, order).await?,
            SalvageAction::Decode { artifact } => decode(&mut tx, b, artifact).await?,
            SalvageAction::Mount { artifact } => {
                sqlx::query("INSERT INTO s001_salvage_mounts SELECT universe,epoch,player,$5,harvest_report FROM s001_salvage_recoveries r
                    WHERE (universe,epoch,player,harvest_report)=($1,$2,$3,$4) AND artifact='tile' AND return_report IS NOT NULL AND used_source IS NULL
                    AND NOT EXISTS(SELECT FROM s001_salvage_surveys WHERE tile=$4 AND settled_at IS NULL)
                    AND NOT EXISTS(SELECT FROM s001_salvage_fixes WHERE (universe,epoch)=($1,$2) AND angle BETWEEN $5 AND $5+1)
                    ON CONFLICT (universe,epoch,player) DO UPDATE SET first_angle=EXCLUDED.first_angle,artifact=EXCLUDED.artifact WHERE s001_salvage_mounts.first_angle<>EXCLUDED.first_angle").bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(artifact)
                    .bind(sky.first_angle as i32).execute(&mut *tx).await.map_err(db_error)?;
            }
            SalvageAction::Unmount { artifact } => {
                sqlx::query("DELETE FROM s001_salvage_mounts WHERE (universe,epoch,player,artifact)=($1,$2,$3,$4)")
                    .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(artifact).execute(&mut *tx).await.map_err(db_error)?;
            }
            _ => {}
        }
        if matches!(action, SalvageAction::DeclineInvitation) {
            sqlx::query("UPDATE s001_invitations SET declined_at=coalesce(declined_at,$4) WHERE (universe,epoch,player)=($1,$2,$3)
                AND message IS NOT NULL AND s001_recruiting($1,$2)")
                .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(crate::ordering::now(&mut tx).await?).execute(&mut *tx).await.map_err(db_error)?;
        }
        let mut data: Value = sqlx::query_scalar(include_str!("briefing.sql"))
            .bind(b.universe.0)
            .bind(b.epoch.0)
            .bind(b.player.0)
            .bind(sky.first_angle as i32)
            .fetch_one(&mut *tx)
            .await
            .map_err(db_error)?;
        Box::pin(crate::lighthouse::briefing(&mut tx, b, &mut data)).await?;
        if let Some(keel) = sqlx::query_scalar::<_, Value>(include_str!("../keel/briefing.sql"))
            .bind(b.universe.0)
            .bind(b.epoch.0)
            .bind(b.player.0)
            .bind(s001::BATTERY)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?
        {
            data["keel"] = keel;
        }
        crate::warfare::briefing(&mut tx, b, &mut data).await?;
        if let Some(story) = crate::recruitment::story(&mut tx, b).await? {
            data["recruitment"] = story;
        }
        if let Some(reserve) = crate::referendum::view(&mut tx, b).await? {
            data["referendum"] = reserve;
        }
        Box::pin(crate::mobilization::briefing(&mut tx, b, &mut data))
            .await
            .map_err(|_| StoreError::CorruptData)?;
        tx.commit().await.map_err(db_error)?;
        Ok(data)
    }
}
async fn decode(tx: &mut Tx<'_>, b: Binding, artifact: Uuid) -> Result<(), StoreError> {
    let at = crate::ordering::now(tx).await?;
    let fleet:Option<Uuid>=sqlx::query_scalar("INSERT INTO s001_salvage_leads
        SELECT r.universe,r.epoch,t.id,r.player,r.harvest_report,$5,t.data->'destination_coordinates',(t.data->>'due_at')::bigint
        FROM s001_salvage_recoveries r JOIN s001_opening_actors a USING(universe,epoch)
        JOIN s001_salvage_runs run ON (run.universe,run.epoch)=(r.universe,r.epoch) JOIN mission_fleets t ON (t.universe,t.owner,t.id)=(a.universe,a.player,run.fleet)
        WHERE (r.universe,r.epoch,r.player,r.harvest_report)=($1,$2,$3,$4) AND r.artifact='bearing' AND r.return_report IS NOT NULL AND r.used_source IS NULL
        AND a.role='recruiter' AND t.data->>'leg'='Outbound' AND t.data->'intent'->>'mission'='Transport'
        AND (t.data->>'due_at')::bigint>$5 AND EXISTS(SELECT FROM jsonb_each_text(t.data->'cargo') c WHERE c.value::bigint>0)
        AND NOT EXISTS(SELECT FROM s001_salvage_leads l WHERE (l.universe,l.epoch,l.fleet)=($1,$2,t.id))
        ORDER BY (t.data->>'due_at')::bigint,t.id LIMIT 1 FOR UPDATE OF t ON CONFLICT DO NOTHING RETURNING fleet")
        .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(artifact).bind(at).fetch_optional(&mut **tx).await.map_err(db_error)?;
    if let Some(fleet) = fleet {
        sqlx::query(
            "UPDATE s001_salvage_recoveries SET used_source=$2,used_at=$3 WHERE harvest_report=$1",
        )
        .bind(artifact)
        .bind(fleet)
        .bind(at)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    }
    Ok(())
}
