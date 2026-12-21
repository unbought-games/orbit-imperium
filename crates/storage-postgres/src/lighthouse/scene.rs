use super::*;

pub(crate) async fn briefing(tx: &mut Tx<'_>, b: Binding, data: &mut Value) -> Db<()> {
    let (u, e, p) = (b.universe.0, b.epoch.0, b.player.0);
    let Some(mut scene)=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('ends',end_ms,'base',jsonb_build_object('galaxy',b.galaxy,'system',b.system,'position',b.position),
 'active',s001_lighthouse_active($1,$2),'outpost',jsonb_build_object('galaxy',z.galaxy,'system',z.system,'position',z.position),
 'bell',EXISTS(SELECT FROM s001_opening_bell v JOIN bodies moon ON moon.id=v.bell AND moon.universe=v.universe WHERE (v.universe,v.epoch)=($1,$2)),
 'firstHull',(SELECT jsonb_build_object('player',m.owner,'yard',coalesce(d.name,'Planet'),'coordinates',jsonb_build_object('galaxy',d.galaxy,'system',d.system,'position',d.position),'at',(m.data->>'first_start_at')::bigint+(m.data->>'unit_duration_ms')::bigint)
 FROM manufacturing_batches m JOIN bodies d ON d.id=m.body WHERE m.universe=$1 AND m.data->'item'->>'id'='Dreadnought' AND (m.data->>'completed_prefix')::bigint>0
 AND NOT EXISTS(SELECT FROM bot_participation WHERE universe=$1 AND player=m.owner)
 AND NOT EXISTS(SELECT FROM s001_opening_actors WHERE universe=$1 AND epoch=$2 AND player=m.owner)
 ORDER BY (m.data->>'first_start_at')::bigint+(m.data->>'unit_duration_ms')::bigint,m.id LIMIT 1))
 FROM s001_lighthouse w JOIN bodies b ON b.id=w.base JOIN bodies z ON z.id=w.outpost WHERE (w.universe,w.epoch)=($1,$2) AND s001_opening_beat($1,$2)='salvage'")
 .bind(u).bind(e).fetch_optional(&mut **tx).await.map_err(db_error)? else{return Ok(())};
    anchorage::briefing(tx, b, &mut scene).await?;
    if scene["active"] != true {
        scene["worlds"] = json!([]);
        data["lighthouse"] = scene;
        return Ok(());
    }
    let mut worlds: Vec<Value> = sqlx::query_scalar(include_str!("scene.sql"))
        .bind(u)
        .bind(e)
        .bind(p)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?;
    let at = now(tx).await?;
    let supply: bool = sqlx::query_scalar("SELECT to_regclass('s001_supply') IS NOT NULL")
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)?;
    let snapshot = power::snapshot(tx, b.universe, b.epoch, b.player).await?;
    for w in &mut worlds {
        if w["mine"] != true {
            continue;
        }
        let d = serde_json::from_value(w["planet"].clone()).map_err(|_| StoreError::CorruptData)?;
        let s = snapshot.at(d, at)?;
        w["power"] = json!({"gross":s.gross/SCALE,"missing":s.missing,"satellites":s.satellites,"queued":s.queued,"ready":s.ready});
        if supply && !w["previous"].is_null() {
            w["supply"]=sqlx::query_scalar::<_,Value>("SELECT jsonb_build_object('release',due_at,'delivered',delivered_at) FROM s001_supply WHERE (universe,epoch,player,attempt)=($1,$2,$3,$4)")
 .bind(u).bind(e).bind(p).bind(serde_json::from_value::<Uuid>(w["previous"].clone()).map_err(|_|StoreError::CorruptData)?).fetch_optional(&mut **tx).await.map_err(db_error)?.unwrap_or(Value::Null)
        }
    }
    scene["worlds"] = Value::Array(worlds);
    data["lighthouse"] = scene;
    Ok(())
}

pub(crate) async fn capture(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    c: &WorldChanges,
    r: &MissionReport,
) -> Db<()> {
    Box::pin(anchorage::capture(tx, i, c, r)).await?;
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
    let (u, e) = (i.universe.0, i.epoch.0);
    let Some((attempt,strike))=sqlx::query_as::<_,(Uuid,Option<Uuid>)>("SELECT id,strike FROM s001_lighthouse_attempts WHERE (universe,epoch,planet,player)=($1,$2,$3,$4) AND ended_at IS NULL AND (strike=$5 OR s001_lighthouse_active($1,$2))")
 .bind(u).bind(e).bind(id.0).bind(expected_owner.0).bind(f.id.0).fetch_optional(&mut **tx).await.map_err(db_error)? else{return Ok(())};
    let mut defenders = vec![];
    for (&player, payload) in &r.payloads {
        let role = if r.kind == "Combat" {
            if player == expected_owner
                || payload["participants"].as_array().is_some_and(|groups| {
                    groups
                        .iter()
                        .any(|g| g["owner"] == json!(player) && g["side"] == "Defender")
                })
            {
                defenders.push(player);
                if player == expected_owner {
                    "host"
                } else {
                    "hold"
                }
            } else {
                "attack"
            }
        } else if f.owner != player {
            continue;
        } else if r.kind == "Espionage" {
            "scout"
        } else {
            "supply"
        };
        sqlx::query("INSERT INTO s001_lighthouse_service SELECT $1,$2,$3,$4,$5,$6,$7,EXISTS(SELECT FROM alliance_affiliation_history h WHERE (h.universe,h.epoch,h.player,h.alliance)=($1,$2,$5,v.alliance) AND valid_from<=$6 AND (valid_until IS NULL OR valid_until>$6))
 FROM s001_opening_bell v WHERE (v.universe,v.epoch)=($1,$2) AND NOT EXISTS(SELECT FROM bot_participation WHERE universe=$1 AND player=$5) AND NOT EXISTS(SELECT FROM s001_opening_actors WHERE universe=$1 AND epoch=$2 AND player=$5) ON CONFLICT DO NOTHING")
 .bind(u).bind(e).bind(attempt).bind(r.id.0).bind(player.0).bind(i.at).bind(role).execute(&mut **tx).await.map_err(db_error)?;
    }
    if r.kind != "Combat" || strike != Some(f.id.0) {
        return Ok(());
    }
    let Some(payload) = r.payloads.get(&expected_owner) else {
        return Ok(());
    };
    let power = power::read(tx, i.universe, i.epoch, expected_owner, id, i.at).await?;
    let outcome = payload["outcome"].as_str().unwrap_or("Unknown");
    let lost: i64 = payload["permanent_losses"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|g| g["owner"] == json!(expected_owner))
        .flat_map(|g| g["units"].as_array().into_iter().flatten())
        .filter_map(|v| v["count"].as_str()?.parse::<i64>().ok())
        .sum();
    let summary = json!({"at":i.at,"outcome":outcome,"lost":lost,"defenders":defenders,"satellites":power.satellites,"gross":power.gross/SCALE});
    sqlx::query("UPDATE s001_lighthouse_attempts SET ended_at=$2,report=$3,outcome=$4,summary=$5 WHERE id=$1").bind(attempt).bind(i.at).bind(r.id.0).bind(outcome).bind(summary).execute(&mut **tx).await.map_err(db_error)?;
    if outcome == "DefenderVictory"
        && i.at < 1799006400000
        && sqlx::query_scalar::<_, bool>("SELECT to_regclass('s001_ark_events') IS NOT NULL")
            .fetch_one(&mut **tx)
            .await
            .map_err(db_error)?
    {
        sqlx::query("INSERT INTO s001_ark_events(universe,epoch,kind,source,at_ms) SELECT $1,$2,'defended',$3,$4 FROM s001_keel_publication WHERE (universe,epoch)=($1,$2) ON CONFLICT DO NOTHING").bind(u).bind(e).bind(r.id.0).bind(i.at).execute(&mut **tx).await.map_err(db_error)?;
    }
    Ok(())
}
