//! Outcome and service facts belong to the same ordered transaction as the
//! report. Never infer a donation from a harvest, or a scout result from stock.
use super::*;

fn whole(value: &Value) -> Option<Resources> {
    let amount = |key: &str| value[key].as_str()?.parse::<i64>().ok()?.checked_div(SCALE);
    Some(Resources {
        metal: amount("metal")?,
        crystal: amount("crystal")?,
        deuterium: amount("deuterium")?,
    })
}

async fn credit(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    r: &MissionReport,
    player: PlayerId,
    role: &str,
    collection: Option<(&DebrisField, Resources)>,
) -> Db<()> {
    sqlx::query("INSERT INTO s001_anchorage_service(universe,epoch,report,player,role,at_ms,field,generation,recovered,fleet)
        SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9,$10
        WHERE NOT EXISTS(SELECT FROM s001_opening_actors WHERE (universe,epoch,player)=($1,$2,$4))
        AND NOT EXISTS(SELECT FROM bot_participation WHERE (universe,player)=($1,$4)) ON CONFLICT DO NOTHING")
        .bind(i.universe.0).bind(i.epoch.0).bind(r.id.0).bind(player.0).bind(role).bind(i.at)
        .bind(collection.map(|(d,_)|d.id.0)).bind(collection.map(|(d,_)|d.generation))
        .bind(collection.map(|(_,amount)|json!(amount))).bind(if role=="recover" {r.fleet.map(|id|id.0)}else{None})
        .execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

pub(super) async fn capture(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    c: &WorldChanges,
    r: &MissionReport,
) -> Db<()> {
    if !matches!(r.kind.as_str(), "Combat" | "Espionage" | "Harvested") {
        return Ok(());
    }
    let Some(f) = r.fleet.and_then(|v| c.records.fleets.get(&v)) else {
        return Ok(());
    };
    let (u, e) = (i.universe.0, i.epoch.0);
    if r.kind == "Harvested" {
        let MissionDestination::Debris { field_identity, .. } = f.intent.destination else {
            return Ok(());
        };
        let Some(d) = c.records.debris.get(&field_identity) else {
            return Ok(());
        };
        let Some(amount) = r
            .payloads
            .get(&f.owner)
            .and_then(|p| whole(&p["harvested"]))
        else {
            return Ok(());
        };
        if amount != Resources::default()
            && sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT FROM s001_anchorage_battles
            WHERE (universe,epoch,field,generation)=($1,$2,$3,$4) AND at_ms<=$5)",
            )
            .bind(u)
            .bind(e)
            .bind(d.id.0)
            .bind(d.generation)
            .bind(i.at)
            .fetch_one(&mut **tx)
            .await
            .map_err(db_error)?
        {
            credit(tx, i, r, f.owner, "recover", Some((d, amount))).await?;
        }
        return Ok(());
    }
    let MissionDestination::Body {
        id, expected_owner, ..
    } = f.intent.destination
    else {
        return Ok(());
    };
    if expected_owner != vigil_recruiter(i.universe, i.epoch)
        || !sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT FROM s001_lighthouse WHERE (universe,epoch,base)=($1,$2,$3))",
        )
        .bind(u)
        .bind(e)
        .bind(id.0)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)?
    {
        return Ok(());
    }
    if r.kind == "Espionage" {
        return credit(tx, i, r, f.owner, "scout", None).await;
    }
    // Detection can also generate a Combat report for the probe. It must
    // not retire the scan, disclose the flight or award an assault.
    if f.intent.mission != Mission::Attack {
        return Ok(());
    }
    let Some(full) = r.payloads.get(&expected_owner) else {
        return Ok(());
    };
    let survivors = full["survivors"]
        .as_array()
        .ok_or(StoreError::CorruptData)?
        .iter()
        .any(|v| {
            v["owner"] == json!(expected_owner)
                && v["side"] == "Defender"
                && v["units"].as_array().is_some_and(|ships| {
                    ships
                        .iter()
                        .any(|s| s["item"]["kind"] == "Ship" && s["count"] != "0")
                })
        });
    let debris = whole(&full["debris"]).ok_or(StoreError::CorruptData)?;
    let field = c
        .records
        .debris
        .get(&combat_debris_id(
            i.universe,
            i.epoch,
            f.destination_coordinates,
        ))
        .filter(|d| d.marker_present && debris != Resources::default());
    sqlx::query("INSERT INTO s001_anchorage_battles(universe,epoch,report,at_ms,field,generation,outcome,survivors,wreckage)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT DO NOTHING")
        .bind(u).bind(e).bind(r.id.0).bind(i.at).bind(field.map(|d|d.id.0)).bind(field.map(|d|d.generation))
        .bind(full["outcome"].as_str().ok_or(StoreError::CorruptData)?).bind(survivors).bind(json!(debris))
        .execute(&mut **tx).await.map_err(db_error)?;
    for g in full["participants"]
        .as_array()
        .ok_or(StoreError::CorruptData)?
    {
        let player =
            serde_json::from_value(g["owner"].clone()).map_err(|_| StoreError::CorruptData)?;
        if player != expected_owner {
            credit(
                tx,
                i,
                r,
                player,
                if g["side"] == "Attacker" {
                    "attack"
                } else {
                    "hold"
                },
                None,
            )
            .await?;
        }
    }
    Ok(())
}

// A report with insufficient espionage never turns into a zero-strength estimate.
fn estimate(fleet: &Value, combat: &CombatRules) -> Option<Resources> {
    if fleet["visibility"] != "Known" {
        return None;
    }
    let units = fleet["value"]
        .as_array()?
        .iter()
        .map(|v| {
            Some((
                serde_json::from_value(v["item"].clone()).ok()?,
                v["count"].as_str()?.parse().ok()?,
            ))
        })
        .collect::<Option<Vec<_>>>()?;
    let wreck = destroyed_ship_debris(
        &[BattleCounts {
            owner: (),
            side: BattleSide::Defender,
            origin: BattleOrigin::Stationed(BodyId::default()),
            units,
        }],
        combat,
    )
    .ok()?;
    Some(Resources::from_values(wreck.values().map(|n| n / SCALE)))
}

pub(super) async fn briefing(tx: &mut Tx<'_>, b: Binding, scene: &mut Value) -> Db<()> {
    let mut facts: Value = sqlx::query_scalar(include_str!("anchorage.sql"))
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.player.0)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)?;
    if facts["scan"].is_object() {
        let rules = crate::facts::rules(tx, b.universe).await?;
        let fleet = facts["scan"]["fleet"].take();
        facts["scan"].as_object_mut().unwrap().remove("fleet");
        facts["scan"]["estimate"] = json!(
            rules
                .artifact
                .world
                .as_ref()
                .and_then(|w| estimate(&fleet, &w.combat))
        );
    }
    let coords =
        serde_json::from_value(scene["base"].clone()).map_err(|_| StoreError::CorruptData)?;
    let field = combat_debris_id(b.universe, b.epoch, coords);
    let d: Option<sqlx::types::Json<DebrisField>> =
        sqlx::query_scalar("SELECT data FROM debris_fields WHERE (universe,id)=($1,$2)")
            .bind(b.universe.0)
            .bind(field.0)
            .fetch_optional(&mut **tx)
            .await
            .map_err(db_error)?;
    facts["field"] = json!(d.and_then(|f| PublicDebris::from_field(&f.0)));
    scene["anchorage"] = facts;
    Ok(())
}
