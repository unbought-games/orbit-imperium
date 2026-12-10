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
