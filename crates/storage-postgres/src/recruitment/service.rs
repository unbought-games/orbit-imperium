use super::*;

pub(crate) async fn story(
    tx: &mut Tx<'_>,
    b: Binding,
) -> std::result::Result<Option<Value>, StoreError> {
    let mut story: Option<Value> = sqlx::query_scalar(include_str!("story.sql"))
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.player.0)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_error)?;
    if let Some(ref mut content)=story && content["orders"].is_object()
        && sqlx::query_scalar::<_,bool>("SELECT to_regclass('s001_warfare_leads') IS NOT NULL AND to_regprocedure('s001_warfare_active(uuid,uuid)') IS NOT NULL")
        .fetch_one(&mut **tx).await.map_err(db_error)? {
        let lead:Option<Value>=sqlx::query_scalar("SELECT jsonb_build_object('coordinates',jsonb_build_object('galaxy',d.galaxy,'system',d.system,'position',d.position),
            'at',l.return_at,'ships',l.ships) FROM s001_warfare_leads l JOIN bodies d ON (d.universe,d.id)=(l.universe,l.planet)
            JOIN s001_opening_bell v ON (v.universe,v.epoch)=(l.universe,l.epoch)
            JOIN alliance_memberships m ON (m.universe,m.epoch,m.alliance)=(v.universe,v.epoch,v.alliance)
            WHERE (l.universe,l.epoch,m.player)=($1,$2,$3) AND s001_warfare_active($1,$2)
            AND d.owner=l.player AND d.kind='Planet'
            AND EXISTS(SELECT FROM bodies moon WHERE (moon.universe,moon.id,moon.owner)=($1,v.bell,v.recruiter))
            AND NOT EXISTS(SELECT FROM alliance_memberships friend WHERE (friend.universe,friend.epoch,friend.player,friend.alliance)=($1,$2,d.owner,v.alliance))
            AND l.observed_at<=$4 AND l.return_at>$4 AND l.ships>0 ORDER BY l.return_at LIMIT 1")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(crate::ordering::now(tx).await?)
            .fetch_optional(&mut **tx).await.map_err(db_error)?;
        if let Some(lead)=lead{content["orders"]["lead"]=lead;}
    }
    Ok(story)
}

// Holding starts without a report. A transport turning home can also be a
// recall, so only a delivery report proves that its cargo changed hands.
pub(crate) async fn settle(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    f: &MissionFleet,
    changes: &WorldChanges,
) -> std::result::Result<(), StoreError> {
    let MissionDestination::Body {
        id, expected_owner, ..
    } = f.intent.destination
    else {
        return Ok(());
    };
    if expected_owner != vigil_recruiter(i.universe, i.epoch) {
        return Ok(());
    }
    let (role, quantity, outcome) = match f.intent.mission {
        Mission::Hold if f.leg == MissionLeg::Holding => (
            "recruitment.guard",
            f.ships.iter().map(|s| s.count).sum::<i64>(),
            "holding",
        ),
        Mission::Transport => {
            let Some(fuel) = changes
                .records
                .reports
                .values()
                .find(|r| r.fleet == Some(f.id) && r.kind == "Delivered")
                .and_then(|r| r.payloads.get(&f.owner))
                .and_then(|p| p["cargo"]["deuterium"].as_str())
                .and_then(|n| n.parse::<i64>().ok())
                .filter(|n| *n > 0)
            else {
                return Ok(());
            };
            ("recruitment.fuel", fuel, "delivered")
        }
        _ => return Ok(()),
    };
    sqlx::query(
        "SELECT s001_record_action($1,$2,$3,$4,$5,$6,$7,$8)
        FROM s001_recruitment c JOIN s001_opening_bell v USING(universe,epoch)
        WHERE (c.universe,c.epoch)=($1,$2) AND c.opened_at IS NOT NULL AND ($7=v.vigil OR
        EXISTS(SELECT FROM s001_salvage_stations WHERE (universe,epoch,body)=($1,$2,$7)))",
    )
    .bind(i.universe.0)
    .bind(i.epoch.0)
    .bind(f.id.0)
    .bind(f.owner.0)
    .bind(role)
    .bind(i.at)
    .bind(id.0)
    .bind(json!({"quantity":quantity,"outcome":outcome}))
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}
