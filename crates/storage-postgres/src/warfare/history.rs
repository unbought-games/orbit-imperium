use super::*;
type StoreResult<T> = std::result::Result<T, StoreError>;

fn quantity(groups: &Value, player: PlayerId) -> i64 {
    groups
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| g["owner"] == json!(player))
        .flat_map(|g| g["units"].as_array().into_iter().flatten())
        .filter_map(|n| n["count"].as_str()?.parse::<i64>().ok())
        .sum()
}

// The report is shared evidence of the faction's losses. Link participants
// to that event without attributing the same kills to every member of a group.
pub(crate) async fn capture(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    c: &WorldChanges,
    r: &MissionReport,
) -> StoreResult<()> {
    if !matches!(r.kind.as_str(), "Combat" | "Espionage" | "Delivered") {
        return Ok(());
    }
    let Some(f) = r.fleet.and_then(|id| c.records.fleets.get(&id)) else {
        return Ok(());
    };
    let MissionDestination::Body {
        id, expected_owner, ..
    } = f.intent.destination
    else {
        return Ok(());
    };
    let Some((sons,alliance)):Option<(Uuid,Uuid)>=sqlx::query_as("SELECT v.recruiter,v.alliance FROM s001_warfare w JOIN s001_opening_bell v USING(universe,epoch)
       WHERE (w.universe,w.epoch)=($1,$2) AND w.installed_at IS NOT NULL AND v.recruiter IN ($3,$4)")
       .bind(i.universe.0).bind(i.epoch.0).bind(f.owner.0).bind(expected_owner.0).fetch_optional(&mut **tx).await.map_err(db_error)? else{return Ok(())};
    for (&player, payload) in &r.payloads {
        if player.0 == sons {
            continue;
        }
        let (role, effect) = match r.kind.as_str() {
            "Combat" => {
                let defended = payload["participants"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|unit| unit["owner"] == json!(player) && unit["side"] == "Defender");
                let role = if player == expected_owner {
                    "defend"
                } else if !defended {
                    "attack"
                } else {
                    "hold"
                };
                (
                    role,
                    json!({"quantity":quantity(&payload["participants"],player),"lost":quantity(&payload["permanent_losses"],player),
                    "sons_lost_in_battle":quantity(&payload["permanent_losses"],PlayerId(sons)),
                    "survived":quantity(&payload["survivors"],player),"outcome":payload["outcome"],"returns":payload["own_returns"]}),
                )
            }
            "Espionage" => ("scout", json!({"quantity":1,"outcome":"observed"})),
            "Delivered" if player == f.owner => (
                "supply",
                json!({"quantity":1,"outcome":"delivered","cargo":payload["cargo"]}),
            ),
            _ => continue,
        };
        sqlx::query("INSERT INTO s001_warfare_service(universe,epoch,source,player,role,at_ms,target,sons,effect)
            SELECT $1,$2,$3,$4,$5,$6,$7,EXISTS(SELECT FROM alliance_affiliation_history
            WHERE (universe,epoch,player,alliance)=($1,$2,$4,$8) AND valid_from<=$6 AND (valid_until IS NULL OR valid_until>$6)),$9
            WHERE NOT EXISTS(SELECT FROM bot_participation WHERE universe=$1 AND player=$4)
            AND NOT EXISTS(SELECT FROM s001_opening_actors WHERE (universe,epoch,player)=($1,$2,$4)) ON CONFLICT DO NOTHING")
            .bind(i.universe.0).bind(i.epoch.0).bind(r.id.0).bind(player.0).bind(format!("warfare.{role}")).bind(i.at).bind(id.0).bind(alliance).bind(effect)
            .execute(&mut **tx).await.map_err(db_error)?;
    }
    Ok(())
}

// This enrichment happens after recipient authorization, never in the saved
// battle payload consumed by report-sharing or newspaper projections.
pub(crate) async fn annotate(
    tx: &mut Tx<'_>,
    b: Binding,
    r: &MissionReport,
    payload: &mut Value,
) -> StoreResult<()> {
    if r.kind != "Combat" {
        return Ok(());
    }
    if let Some(note) = sqlx::query_scalar::<_, Value>(
        "SELECT jsonb_build_object('origin',f.data->'origin_coordinates','homecoming',o.return_at,'ships',l.ships,'ship',l.ship)
       FROM s001_warfare_orders o JOIN mission_fleets f ON f.id=o.result
       LEFT JOIN s001_warfare_leads l ON (l.report,l.planet,l.player,l.return_at)=(o.evidence,o.target,o.player,o.return_at)
       WHERE (o.universe,o.epoch,o.player,o.result)=($1,$2,$3,$4) AND task IN ('raid','intercept')",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(b.player.0)
    .bind(r.fleet.map(|v| v.0))
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?
    {
        payload["warfare"] = note;
    }
    Ok(())
}
pub(crate) async fn briefing(tx: &mut Tx<'_>, b: Binding, data: &mut Value) -> StoreResult<()> {
    let now = crate::ordering::now(tx).await?;
    let scene: Option<Value> = sqlx::query_scalar(include_str!("briefing.sql"))
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.player.0)
        .bind(now)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_error)?;
    if let Some(scene) = scene {
        data["warfare"] = scene
    }
    Ok(())
}
