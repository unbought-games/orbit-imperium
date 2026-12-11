use super::*;

pub(super) async fn contacts(
    tx: &mut Tx<'_>,
    input: &OrderedInput,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    // Multi-fleet battles can include several origins belonging to the same
    // player. Match each arrival to its own launch, never just the lead fleet.
    let rows:Vec<(Uuid,Uuid,Value)>=sqlx::query_as("SELECT launch.player,launch.object,
        jsonb_build_object('origin',launch.facts->'origin','target',b.object,'coordinates',b.facts->'target_coordinates',
        'origin_coordinates',f->'origin_coordinates','launch',launch.input,'battle',b.input)
        FROM achievement_observations b CROSS JOIN LATERAL jsonb_array_elements(b.facts->'fleets') f
        JOIN achievement_observations launch ON launch.object=(f->>'id')::uuid AND launch.kind='raid-launch'
        AND launch.universe=$1 AND launch.epoch=$2 AND launch.player=(f->>'owner')::uuid
        WHERE b.universe=$1 AND b.epoch=$2 AND b.input=$3 AND b.kind='pvp-battle'
           AND launch.facts->>'target'=b.object::text")
        .bind(input.universe.0).bind(input.epoch.0).bind(input.id.0)
        .fetch_all(&mut **tx).await.map_err(db_error)?;
    for (owner, fleet, facts) in rows {
        let p = PlayerId(owner);
        observe(tx, input, "raid-contact", p, fleet, facts.clone()).await?;
        let proof:Option<Uuid>=sqlx::query_scalar("SELECT d.input FROM achievement_observations d
            WHERE d.universe=$1 AND d.epoch=$2 AND d.player=$3 AND d.kind='military-deploy'
              AND d.object=$4 AND d.at_ms BETWEEN $5::bigint-86400000 AND $5 AND
                (SELECT count(DISTINCT (c.facts->'coordinates'->>'galaxy',c.facts->'coordinates'->>'system'))
                 FROM achievement_observations c JOIN achievement_observations l ON l.universe=c.universe AND l.epoch=c.epoch
                     AND l.input=(c.facts->>'launch')::uuid AND l.kind='raid-launch' AND l.player=c.player AND l.object=c.object
                 WHERE c.universe=d.universe AND c.epoch=d.epoch AND c.player=d.player AND c.kind='raid-contact'
                     AND c.facts->>'origin'=d.object::text AND c.at_ms BETWEEN d.at_ms AND $5
                     AND (l.at_ms,l.phase,l.sequence)>(d.at_ms,d.phase,d.sequence))>=2
            ORDER BY d.at_ms DESC LIMIT 1")
            .bind(input.universe.0).bind(input.epoch.0).bind(owner)
            .bind(serde_json::from_value::<Uuid>(facts["origin"].clone()).map_err(|_|StoreError::CorruptData)?)
            .bind(input.at).fetch_optional(&mut **tx).await.map_err(db_error)?;
        if let Some(deploy) = proof {
            grants.push(Grant::new(
                p,
                "new-neighbors",
                json!({"deploy":deploy,"battle":input.id,"fleet":fleet}),
            ));
        }
    }
    Ok(())
}

pub(super) async fn abandoned(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    a: &Abandonment,
    g: &ColonyGenesis,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    let proof: Option<(Uuid, Uuid)> = sqlx::query_as(include_str!("mobile_attack_base.sql"))
        .bind(i.universe.0)
        .bind(i.epoch.0)
        .bind(a.owner.0)
        .bind(a.body.to_string())
        .bind(g.created_at)
        .bind(i.at)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_error)?;
    if let Some((battle, fleet)) = proof {
        grants.push(Grant::new(a.owner,"mobile-attack-base",json!({"colony":a.body,"founded":g.input,"battle":battle,"fleet":fleet,"abandoned":i.id})));
    }
    Ok(())
}

pub(super) async fn mine_completion(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    c: &ChangeSet,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    for construction in &c.constructions {
        if !matches!(
            construction.building,
            Building::MetalMine | Building::CrystalMine | Building::DeuteriumSynthesizer
        ) || construction.status != ConstructionStatus::Completed
            || !s.bodies.get(&construction.body).is_some_and(|b| {
                b.levels.get(&construction.building).copied().unwrap_or(0)
                    < construction.target_level
            })
        {
            continue;
        }
        let delivery:Option<Uuid>=sqlx::query_scalar("SELECT o.input FROM achievement_observations o JOIN colony_genesis g ON o.facts->>'target'=g.id::text
            WHERE o.universe=$1 AND o.epoch=$2 AND o.kind='cargo-arrival' AND o.player=$3
            AND o.facts->>'recipient'=o.player::text AND g.id=$4 AND $5 BETWEEN (g.data->>'created_at')::bigint AND (g.data->>'created_at')::bigint+86400000
            AND o.at_ms>=(g.data->>'created_at')::bigint AND (o.at_ms,o.phase,o.sequence)<($5,$6,$7) ORDER BY o.at_ms LIMIT 1")
            .bind(i.universe.0).bind(i.epoch.0).bind(construction.owner.0).bind(construction.body.0)
            .bind(i.at).bind(i.phase).bind(i.sequence).fetch_optional(&mut **tx).await.map_err(db_error)?;
        if let Some(receipt) = delivery {
            grants.push(Grant::new(construction.owner,"mine-starter-kit",json!({"delivery":receipt,"construction":construction.id,"colony":construction.body})));
        }
    }
    Ok(())
}
