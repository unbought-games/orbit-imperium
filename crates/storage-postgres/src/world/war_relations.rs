use super::*;

/// Source history since the oldest relevant launch, scoped to the players being compared.
/// Affiliation rows also split when an alliance changes its name or tag. Those splits
/// preserve report identity but do not end a membership or start a grace period.
pub(crate) async fn war_relations(
    tx: &mut Tx<'_>,
    universe: UniverseId,
    epoch: Epoch,
    players: &[PlayerId],
    from: Timestamp,
    through: Timestamp,
) -> Result<WarRelations, StoreError> {
    let ids: Vec<_> = players.iter().map(|p| p.0).collect();
    let rows = sqlx::query(
        "SELECT id,player,alliance,valid_from,valid_until,departure_reason
        FROM alliance_affiliation_history WHERE universe=$1 AND epoch=$2 AND player=ANY($3)
        AND valid_from <= $5 AND (valid_until IS NULL OR valid_until >= $4)
        ORDER BY player,valid_from,id",
    )
    .bind(universe.0)
    .bind(epoch.0)
    .bind(&ids)
    .bind(from)
    .bind(through)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    let mut memberships = Vec::<WarMembership>::new();
    let mut renamed = false;
    for row in rows {
        let departure: Option<String> = row.try_get("departure_reason").map_err(db_error)?;
        let record = row.try_get("id").map_err(db_error)?;
        let m = WarMembership {
            first_record: record,
            last_record: record,
            player: PlayerId(row.try_get("player").map_err(db_error)?),
            alliance: row.try_get("alliance").map_err(db_error)?,
            from: row.try_get("valid_from").map_err(db_error)?,
            until: row.try_get("valid_until").map_err(db_error)?,
            left_voluntarily: departure.as_deref() == Some("left"),
        };
        if let Some(last) = memberships.last_mut()
            && renamed
            && last.player == m.player
            && last.alliance == m.alliance
            && last.until == Some(m.from)
        {
            last.last_record = m.last_record;
            last.until = m.until;
            last.left_voluntarily = m.left_voluntarily;
        } else {
            memberships.push(m);
        }
        renamed = departure.as_deref() == Some("renamed");
    }
    let parties: Vec<_> = memberships
        .iter()
        .map(|m| m.alliance)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if parties.len() < 2 {
        return Ok(WarRelations::default());
    }
    let rows = sqlx::query(
        "SELECT id,declarer,opponent,starts_at,ends_at FROM alliance_wars
        WHERE universe=$1 AND epoch=$2 AND declarer=ANY($3) AND opponent=ANY($3)
          AND declared_at <= $5 AND ends_at >= $4 ORDER BY starts_at,id",
    )
    .bind(universe.0)
    .bind(epoch.0)
    .bind(&parties)
    .bind(from)
    .bind(through)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    let wars = rows
        .iter()
        .map(|row| {
            Ok(CombatWar {
                id: row.try_get("id").map_err(db_error)?,
                declarer: row.try_get("declarer").map_err(db_error)?,
                opponent: row.try_get("opponent").map_err(db_error)?,
                starts_at: row.try_get("starts_at").map_err(db_error)?,
                ends_at: row.try_get("ends_at").map_err(db_error)?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    if wars.is_empty() {
        return Ok(WarRelations::default());
    }
    Ok(WarRelations { memberships, wars })
}

pub(super) async fn for_launch(
    tx: &mut Tx<'_>,
    u: UniverseId,
    epoch: Epoch,
    input: &Input,
    id: Option<InputId>,
) -> Result<Option<WarRelations>, StoreError> {
    let (
        Some(id),
        Input::Command(Command::World {
            action: WorldAction::LaunchFleet { intent, .. },
        }),
    ) = (id, input)
    else {
        return Ok(None);
    };
    let MissionDestination::Body { expected_owner, .. } = intent.destination else {
        return Ok(None);
    };
    if !matches!(intent.mission, Mission::Attack | Mission::DestroyMoon) {
        return Ok(None);
    }
    let (actor, at) = sqlx::query_as::<_, (uuid::Uuid, i64)>(
        "SELECT actor, at_ms FROM commands WHERE universe=$1 AND input_id=$2",
    )
    .bind(u.0)
    .bind(id.0)
    .fetch_one(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(Some(
        war_relations(tx, u, epoch, &[PlayerId(actor), expected_owner], at, at).await?,
    ))
}

pub(super) async fn hydrate_view(
    tx: &mut Tx<'_>,
    b: Binding,
    state: &mut GameState,
    query: &WorldQueryKind,
    at: Timestamp,
) -> Result<(), StoreError> {
    if let WorldQueryKind::FleetQuote { intent } = query
        && matches!(intent.mission, Mission::Attack | Mission::DestroyMoon)
        && let MissionDestination::Body {
            id, expected_owner, ..
        } = intent.destination
    {
        let world = state.world.as_mut().ok_or(StoreError::CorruptData)?;
        let from = world
            .records
            .fleets
            .values()
            .filter(|f| {
                f.owner == b.player
                    && f.leg == MissionLeg::Outbound
                    && f.intent.destination == intent.destination
            })
            .map(|f| f.launched_at)
            .min()
            .unwrap_or(at);
        world.records.war_relations = war_relations(
            tx,
            b.universe,
            b.epoch,
            &[b.player, expected_owner],
            from,
            at,
        )
        .await?;
        world.records.attack_contacts =
            bashing::contacts(tx, b.universe, b.epoch, id, &[b.player], at).await?;
    }
    if let WorldQueryKind::Galaxy { galaxy, system } = query {
        let players = state
            .bodies
            .values()
            .filter(|body| body.coordinates.galaxy == *galaxy && body.coordinates.system == *system)
            .map(|body| body.owner)
            .chain([b.player])
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        state
            .world
            .as_mut()
            .ok_or(StoreError::CorruptData)?
            .records
            .war_relations = war_relations(tx, b.universe, b.epoch, &players, at, at).await?;
    }
    Ok(())
}

pub(crate) async fn war_departure_count(
    tx: &mut Tx<'_>,
    b: Binding,
    at: Timestamp,
) -> Result<u64, StoreError> {
    let attacks = sqlx::query_as::<_,(uuid::Uuid, Timestamp, Timestamp, Option<sqlx::types::Json<WarLaunch>>)>(
        "SELECT (f.data->'intent'->'destination'->>'expected_owner')::uuid, (f.data->>'launched_at')::bigint,
                coalesce(g.data->>'arrival_at', f.data->>'due_at')::bigint, f.data->'war_launch'
         FROM mission_fleets f LEFT JOIN attack_groups g ON g.universe=f.universe
           AND g.data->>'resolved_at' IS NULL AND g.data->'members' ? f.id::text
         WHERE f.universe=$1 AND f.owner=$2 AND f.data->>'leg'='Outbound'
           AND f.data->'intent'->>'mission' IN ('Attack','DestroyMoon')
           AND f.data->'intent'->'destination'->>'expected_owner' IS NOT NULL
           AND coalesce(g.data->>'arrival_at', f.data->>'due_at')::bigint >= $3")
        .bind(b.universe.0).bind(b.player.0).bind(at).fetch_all(&mut **tx).await.map_err(db_error)?;
    let from = attacks.iter().map(|a| a.1).min().unwrap_or(at);
    let players = attacks
        .iter()
        .map(|a| PlayerId(a.0))
        .chain([b.player])
        .collect::<BTreeSet<_>>();
    if attacks.is_empty() {
        return Ok(0);
    }
    let players = players.into_iter().collect::<Vec<_>>();
    let facts = war_relations(tx, b.universe, b.epoch, &players, from, at).await?;
    let after = facts.clone().after_departure(b.player, at);
    Ok(attacks
        .into_iter()
        .filter(|(target, _, impact, stamp)| {
            facts
                .exempt_fleet(
                    b.player,
                    PlayerId(*target),
                    stamp.as_ref().map(|s| &s.0),
                    *impact,
                )
                .is_some()
                && after
                    .exempt_fleet(
                        b.player,
                        PlayerId(*target),
                        stamp.as_ref().map(|s| &s.0),
                        *impact,
                    )
                    .is_none()
        })
        .count() as u64)
}
