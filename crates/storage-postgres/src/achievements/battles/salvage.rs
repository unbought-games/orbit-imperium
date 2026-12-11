use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Source {
    participants: Vec<PlayerId>,
    combatants: Vec<PlayerId>,
    losses: Vec<PlayerId>,
}

pub(super) async fn harvest(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    report: &MissionReport,
    fleet: &MissionFleet,
    old: &WorldRecords,
    new: &WorldRecords,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    let MissionDestination::Debris { field_identity, .. } = fleet.intent.destination else {
        return Ok(());
    };
    let (Some(before), Some(after)) = (
        old.debris.get(&field_identity),
        new.debris.get(&field_identity),
    ) else {
        return Ok(());
    };
    let recovered = before.total() - after.total();
    if recovered <= 0 {
        return Ok(());
    }
    let resource_evidence = json!({"report":report.id,"field":field_identity,"fleet":fleet.id,"harvested_micro":recovered.to_string()});
    grants.push(Grant::new(
        fleet.owner,
        "scrap-metal",
        resource_evidence.clone(),
    ));
    if after.total() == 0 && recovered >= 1_000_000 * i128::from(SCALE) {
        grants.push(Grant::new(fleet.owner, "nothing-wasted", resource_evidence));
    }
    let source:Option<(Uuid,i64,sqlx::types::Json<Source>)>=sqlx::query_as(
        "SELECT input,at_ms,facts FROM achievement_observations WHERE universe=$1 AND epoch=$2 AND object=$3
         AND kind='battle-opened-field' AND (at_ms,phase,sequence)<($4,$5,$6) ORDER BY at_ms DESC,phase DESC,sequence DESC LIMIT 1")
        .bind(i.universe.0).bind(i.epoch.0).bind(field_identity.0).bind(i.at).bind(i.phase).bind(i.sequence)
        .fetch_optional(&mut **tx).await.map_err(db_error)?;
    let Some((battle, opened, sqlx::types::Json(source))) = source else {
        return Ok(());
    };
    let evidence = json!({"battle":battle,"field":field_identity,"harvest":report.id});
    if source.losses.contains(&fleet.owner) {
        grants.push(Grant::new(fleet.owner, "mine-again", evidence.clone()));
    }
    if !source.participants.contains(&fleet.owner) {
        // Multiple partial loads count as one battle. The battle input is a
        // fresh identity even when a later battle refills the same field.
        observe(
            tx,
            i,
            "outside-harvest",
            fleet.owner,
            battle,
            json!({"report":report.id,"sat_out":!source.combatants.contains(&fleet.owner)}),
        )
        .await?;
        let count:i64=sqlx::query_scalar(
            "SELECT count(*) FROM (SELECT DISTINCT object FROM achievement_observations WHERE universe=$1 AND epoch=$2 AND player=$3 AND kind='outside-harvest' LIMIT 3) b")
            .bind(i.universe.0).bind(i.epoch.0).bind(fleet.owner.0).fetch_one(&mut **tx).await.map_err(db_error)?;
        if count >= 3 {
            grants.push(Grant::new(fleet.owner, "third-party", evidence.clone()));
        }
        if after.total() == 0 && i.at - opened <= 60_000 {
            grants.push(Grant::new(fleet.owner, "curbside", evidence));
        }
    }
    Ok(())
}

pub(super) async fn cleared(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    id: OperationId,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    let rows: Vec<(Uuid, Uuid, Uuid)> = sqlx::query_as(include_str!("cleared.sql"))
        .bind(i.universe.0)
        .bind(i.epoch.0)
        .bind(id.0)
        .bind(i.at)
        .bind(i.phase)
        .bind(i.sequence)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?;
    for (player, harvest, battle) in rows {
        grants.push(Grant::new(
            PlayerId(player),
            "before-the-dust-settles",
            json!({"field":id,"battle":battle,"harvest_input":harvest,"cleared_input":i.id}),
        ));
    }
    Ok(())
}
