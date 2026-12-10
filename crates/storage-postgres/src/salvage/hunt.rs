use super::*;
use orbit_application::SocialAction;
use uuid::Uuid;

fn escort_units(groups: &Value, sons: PlayerId) -> bool {
    groups.as_array().into_iter().flatten().any(|group| {
        group["side"] == "Defender"
            && group["owner"] == json!(sons)
            && group["units"].as_array().into_iter().flatten().any(|unit| {
                unit["item"]["kind"] == "Ship"
                    && unit["count"]
                        .as_str()
                        .and_then(|n| n.parse::<i64>().ok())
                        .is_some_and(|n| n > 0)
            })
    })
}

pub(super) async fn capture(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    changes: &WorldChanges,
    report: &MissionReport,
    station: BodyId,
) -> Result<(), StoreError> {
    let Some((sons, account)): Option<(Uuid,Uuid)> = sqlx::query_as("SELECT a.player,m.account FROM s001_salvage_stations s
        JOIN s001_opening_actors a USING(universe,epoch) JOIN universe_memberships m ON (m.universe,m.player)=(a.universe,a.player)
        JOIN bodies b ON (b.id,b.owner)=(s.body,a.player)
        WHERE (s.universe,s.epoch,s.body)=($1,$2,$3) AND a.role='recruiter' AND s001_opening_beat($1,$2)='salvage'")
        .bind(i.universe.0).bind(i.epoch.0).bind(station.0).fetch_optional(&mut **tx).await.map_err(db_error)? else {return Ok(())};
    let sons = PlayerId(sons);
    let Some(detail) = report.payloads.get(&sons) else {
        return Ok(());
    };
    if !escort_units(&detail["participants"], sons) {
        return Ok(());
    }
    let lost = escort_units(&detail["permanent_losses"], sons);
    let sender = Binding {
        universe: i.universe,
        epoch: i.epoch,
        player: sons,
        account: AccountId(account),
    };
    for fleet in changes.records.fleets.values() {
        let Some(raid) = &fleet.raid else { continue };
        if raid.encounter != report.event || raid.loot.values().iter().all(|v| *v == 0) {
            continue;
        }
        let inserted = sqlx::query("INSERT INTO s001_salvage_hunts(universe,epoch,player,report,body,fleet,loot,escort_loss,debris)
            SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9 WHERE NOT EXISTS(SELECT FROM bot_participation WHERE universe=$1 AND player=$3)
            AND NOT EXISTS(SELECT FROM s001_opening_actors WHERE universe=$1 AND epoch=$2 AND player=$3) ON CONFLICT DO NOTHING")
            .bind(i.universe.0).bind(i.epoch.0).bind(fleet.owner.0).bind(report.id.0).bind(station.0).bind(fleet.id.0)
            .bind(json!(raid.loot)).bind(lost).bind(&detail["debris"]).execute(&mut **tx).await.map_err(db_error)?.rows_affected();
        if inserted == 0 {
            continue;
        }
        crate::social::lock(tx, sender).await?;
        if crate::social::blocked(tx, sender, fleet.owner).await? {
            continue;
        }
        let cargo = if raid.loot.deuterium > 0 {
            "fuel"
        } else {
            "cargo"
        };
        let body = if lost && positive(&detail["debris"]) {
            format!(
                "You can keep the {cargo}. If you go back for the wreck at {}, listen on the tug frequency. My brother flew escort. — Sons quartermaster",
                orbit_engine::world_edit::coordinate_label(fleet.destination_coordinates)
            )
        } else {
            format!(
                "I signed for that {cargo} this morning. How far did it get you? — Sons quartermaster"
            )
        };
        let action = SocialAction::Send {
            player: fleet.owner,
            body,
        };
        let message = crate::social::commands::apply(tx, sender, &action, i.at).await?;
        crate::social::invalidate_social(tx, sender, &action, message).await?;
        sqlx::query(
            "UPDATE s001_salvage_hunts SET message=$4 WHERE (universe,epoch,player)=($1,$2,$3)",
        )
        .bind(i.universe.0)
        .bind(i.epoch.0)
        .bind(fleet.owner.0)
        .bind(message)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    }
    Ok(())
}
