use super::*;

pub(super) async fn lock(tx: &mut Tx<'_>, u: UniverseId, e: Epoch) -> Result<(), StoreError> {
    sqlx::query("SELECT epoch FROM s001_salvage WHERE (universe,epoch)=($1,$2) FOR UPDATE")
        .bind(u.0)
        .bind(e.0)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(())
}

pub(crate) async fn launch(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    f: &MissionFleet,
    angle: u32,
) -> Result<(), StoreError> {
    lock(tx, i.universe, i.epoch).await?;
    let first = 1 + 2 * ((angle as i32 - 1) / 2);
    let tile:Option<uuid::Uuid>=sqlx::query_scalar("DELETE FROM s001_salvage_mounts WHERE (universe,epoch,player)=($1,$2,$3)
        RETURNING CASE WHEN first_angle=$4 AND NOT EXISTS(SELECT FROM s001_salvage_fixes WHERE (universe,epoch)=($1,$2) AND angle BETWEEN $4 AND $4+1) THEN artifact END").bind(i.universe.0).bind(i.epoch.0).bind(f.owner.0).bind(first)
        .fetch_optional(&mut **tx).await.map_err(db_error)?.flatten();
    sqlx::query("INSERT INTO s001_salvage_surveys(universe,epoch,fleet,player,angle,tile,launched_at,observation_at)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8)").bind(i.universe.0).bind(i.epoch.0).bind(f.id.0).bind(f.owner.0)
        .bind(angle as i32).bind(tile).bind(i.at).bind(f.due_at).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

pub(super) async fn settle(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    f: &MissionFleet,
    report: ReportId,
    angle: u32,
) -> Result<(), StoreError> {
    lock(tx, i.universe, i.epoch).await?;
    let tile: Option<uuid::Uuid> = sqlx::query_scalar(
        "UPDATE s001_salvage_surveys SET settled_at=$4,report=$5,completed=$6
        WHERE (universe,epoch,fleet)=($1,$2,$3) AND settled_at IS NULL RETURNING tile",
    )
    .bind(i.universe.0)
    .bind(i.epoch.0)
    .bind(f.id.0)
    .bind(i.at)
    .bind(report.0)
    .bind(f.return_reason == Some(MissionReturnReason::MissionComplete))
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    if f.return_reason != Some(MissionReturnReason::MissionComplete) {
        return Ok(());
    }
    let angle = angle as i32;
    let linked = if tile.is_some() {
        if angle % 2 == 1 { angle + 1 } else { angle - 1 }
    } else {
        angle
    };
    let added=sqlx::query("INSERT INTO s001_salvage_fixes SELECT $1,$2,n,$3 FROM generate_series($4::int,$5::int) n ON CONFLICT DO NOTHING")
        .bind(i.universe.0).bind(i.epoch.0).bind(f.id.0).bind(angle.min(linked)).bind(angle.max(linked))
        .execute(&mut **tx).await.map_err(db_error)?.rows_affected();
    if let Some(tile) = tile
        && added == 2
    {
        sqlx::query("UPDATE s001_salvage_recoveries SET used_source=$2,used_at=$3 WHERE harvest_report=$1 AND used_source IS NULL")
            .bind(tile).bind(f.id.0).bind(i.at).execute(&mut **tx).await.map_err(db_error)?;
    }
    Ok(())
}

impl crate::PgStore {
    pub(super) async fn signal_observers(&self, u: UniverseId, e: Epoch) -> Result<(), StoreError> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let pair:Option<(uuid::Uuid,uuid::Uuid,uuid::Uuid,uuid::Uuid)>=sqlx::query_as(
            "SELECT tile.player,probe.player,a.player,m.account FROM s001_salvage_supply s
             JOIN s001_opening_actors a USING(universe,epoch) JOIN universe_memberships m USING(universe,player)
             CROSS JOIN LATERAL (SELECT player FROM s001_salvage_recoveries WHERE (universe,epoch)=(s.universe,s.epoch)
                 AND artifact='tile' AND returned_at IS NOT NULL ORDER BY returned_at,harvest_report LIMIT 1) tile
             CROSS JOIN LATERAL (SELECT player FROM s001_salvage_surveys WHERE (universe,epoch)=(s.universe,s.epoch)
                 AND completed ORDER BY settled_at,fleet LIMIT 1) probe
             WHERE (s.universe,s.epoch)=($1,$2) AND a.role='tern' AND s.radio_checked_at IS NULL AND s001_opening_beat($1,$2)='salvage'
             FOR UPDATE OF s").bind(u.0).bind(e.0).fetch_optional(&mut *tx).await.map_err(db_error)?;
        if let Some((finder, pilot, actor, account)) = pair {
            if finder != pilot {
                let tern = Binding {
                    universe: u,
                    epoch: e,
                    player: PlayerId(actor),
                    account: AccountId(account),
                };
                self.opening_radio(&mut tx,tern,"Our pilot logged those red flashes. Who found the tile with the two red marks?".into()).await.map_err(|_|StoreError::Unavailable)?;
            }
            sqlx::query(
                "UPDATE s001_salvage_supply SET radio_checked_at=$3 WHERE (universe,epoch)=($1,$2)",
            )
            .bind(u.0)
            .bind(e.0)
            .bind(crate::ordering::now(&mut tx).await?)
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        }
        tx.commit().await.map_err(db_error)
    }
}
