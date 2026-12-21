//! R3 focused records under the existing universe gate. Player closure is bounded by the saved topology.
use crate::{ordering::*, *};
use orbit_application::*;
use orbit_engine::*;
use sqlx::Row;
use std::collections::{BTreeMap, BTreeSet};
async fn records<T: serde::de::DeserializeOwned>(
    tx: &mut Tx<'_>,
    u: UniverseId,
    table: &str,
) -> Result<Vec<T>, StoreError> {
    // table names are private compile-time call sites, never request data.
    sqlx::query_scalar::<_, serde_json::Value>(&format!(
        "SELECT data FROM {table} WHERE universe=$1 ORDER BY data::text"
    ))
    .bind(u.0)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?
    .into_iter()
    .map(decode)
    .collect()
}
/// `rules` must be validated for `u` by `facts::rules` in this transaction.
pub(crate) async fn load(
    tx: &mut Tx<'_>,
    u: UniverseId,
    epoch: Epoch,
    rules: &Ruleset,
    input: &Input,
    input_id: Option<InputId>,
) -> Result<GameState, StoreError> {
    let mut selected = crate::scoped_facts::Selection {
        all: true,
        ..Default::default()
    };
    let owners: Vec<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM players WHERE universe=$1 ORDER BY id")
            .bind(u.0)
            .fetch_all(&mut **tx)
            .await
            .map_err(db_error)?;
    selected.owners.extend(owners.into_iter().map(PlayerId));
    load_selected(tx, u, epoch, rules, input, input_id, selected).await
}
/// Share the transaction's validated rules across every selected owner.
pub(crate) async fn load_selected(
    tx: &mut Tx<'_>,
    u: UniverseId,
    epoch: Epoch,
    rules: &Ruleset,
    input: &Input,
    input_id: Option<InputId>,
    selected: crate::scoped_facts::Selection,
) -> Result<GameState, StoreError> {
    let launch = input_id.is_some()
        && matches!(
            input,
            Input::Command(Command::World {
                action: WorldAction::LaunchFleet { .. }
            })
        );
    let requested_owners: Vec<_> = selected.owners.iter().map(|p| p.0).collect();
    let owners: Vec<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM players WHERE universe=$1 AND id=ANY($2) ORDER BY id")
            .bind(u.0)
            .bind(&requested_owners)
            .fetch_all(&mut **tx)
            .await
            .map_err(db_error)?;
    let capacity = rules
        .artifact
        .universe
        .as_ref()
        .ok_or(StoreError::CorruptData)?
        .homeworld_capacity()
        .map_err(|_| StoreError::CorruptData)?;
    if owners.len() > capacity as usize {
        let live: i64 = sqlx::query_scalar("SELECT count(*) FROM players p LEFT JOIN player_policies x ON x.universe=p.universe AND x.id=p.id WHERE p.universe=$1 AND p.id=ANY($2) AND (x.data->>'lifecycle' IS DISTINCT FROM 'Removed')")
            .bind(u.0).bind(&owners).fetch_one(&mut **tx).await.map_err(db_error)?;
        if live > i64::from(capacity) {
            return Err(StoreError::CorruptData);
        }
    }
    let mut all: Option<GameState> = None;
    for owner in &owners {
        let part = crate::progression_state::load(
            tx,
            u,
            epoch,
            rules,
            Actor::Player(PlayerId(*owner)),
            input,
            input_id,
        )
        .await?;
        if let Some(s) = &mut all {
            s.bodies.extend(part.bodies);
            s.players.extend(part.players);
            s.inventories.extend(part.inventories);
            s.research.extend(part.research);
            s.constructions.extend(part.constructions);
            s.production_settings.extend(part.production_settings);
            s.research_operations.extend(part.research_operations);
            s.manufacturing_batches.extend(part.manufacturing_batches);
            s.collection_revisions.extend(part.collection_revisions);
            macro_rules! union{($($field:ident),*)=>{$(s.coverage.$field.extend(part.coverage.$field);)*};}
            union!(
                bodies,
                operations,
                fleet_ids,
                construction_bodies,
                inventory_owners,
                research_players,
                fleet_owners,
                production_bodies,
                research_operation_ids,
                research_slot_players,
                owned_body_players,
                lab_construction_players,
                manufacturing_operation_ids,
                manufacturing_bodies
            );
        } else {
            all = Some(part);
        }
    }
    let mut s = all.unwrap_or_else(|| GameState {
        world: None,
        production_settings: BTreeMap::new(),
        research_operations: BTreeMap::new(),
        manufacturing_batches: BTreeMap::new(),
        progression_reservations: BTreeMap::new(),
        fleets: BTreeMap::new(),
        reports: BTreeMap::new(),
        universe: u,
        epoch,
        profile_hash: rules.hash.clone(),
        bodies: BTreeMap::new(),
        players: BTreeMap::new(),
        inventories: Vec::new(),
        research: BTreeMap::new(),
        constructions: BTreeMap::new(),
        coverage: FactCoverage::default(),
        collection_revisions: BTreeMap::new(),
    });
    if let Input::Command(Command::World {
        action: WorldAction::LaunchFleet { intent, .. },
    }) = input
    {
        s.coverage.bodies.insert(intent.origin);
        if let MissionDestination::Body { id, .. } = intent.destination {
            s.coverage.bodies.insert(id);
        }
    }
    s.inventories.sort_by_key(|x| (x.body, x.owner, x.item));
    let body_ids: Vec<_> = s.bodies.keys().map(|id| id.0).collect();
    let owner_strings: Vec<_> = owners.iter().map(ToString::to_string).collect();
    let coordinate_values: Vec<_> = selected
        .coordinates
        .iter()
        .map(|c| serde_json::to_value(c).expect("coordinates"))
        .collect();
    let mut policies: Vec<PlayerPolicy> = if selected.all {
        records(tx, u, "player_policies").await?
    } else {
        sqlx::query_scalar(
            "SELECT data FROM player_policies WHERE universe=$1 AND id=ANY($2) ORDER BY id",
        )
        .bind(u.0)
        .bind(&owners)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?
        .into_iter()
        .map(decode)
        .collect::<Result<_, _>>()?
    };
    let activity: Vec<BodyActivity> = if selected.all {
        records(tx, u, "body_activity").await?
    } else {
        sqlx::query_scalar(
            "SELECT data FROM body_activity WHERE universe=$1 AND id=ANY($2) ORDER BY id",
        )
        .bind(u.0)
        .bind(&body_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?
        .into_iter()
        .map(decode)
        .collect::<Result<_, _>>()?
    };
    let debris: Vec<DebrisField> = if selected.all {
        records(tx, u, "debris_fields").await?
    } else {
        sqlx::query_scalar("SELECT data FROM debris_fields WHERE universe=$1 AND data->'coordinates'=ANY($2) ORDER BY id")
            .bind(u.0).bind(&coordinate_values).fetch_all(&mut **tx).await.map_err(db_error)?.into_iter().map(decode).collect::<Result<_,_>>()?
    };
    let fleet_id = match input {
        Input::Command(Command::World {
            action: WorldAction::RecallMission { fleet },
        })
        | Input::Command(Command::World {
            action:
                WorldAction::SupplyHoldingFleet {
                    intent: DepotSupplyIntent { fleet, .. },
                    ..
                },
        })
        | Input::Event(ScheduledEvent::FleetLegDue { fleet, .. }) => Some(fleet.0),
        _ => None,
    };
    if let (
        Some(input_id),
        Input::Command(Command::World {
            action: WorldAction::LaunchFleet { .. },
        }),
    ) = (input_id, input)
    {
        let derived = derived_id(input_id, "mission:0");
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mission_fleets WHERE id=$1)")
                .bind(derived)
                .fetch_one(&mut **tx)
                .await
                .map_err(db_error)?;
        if exists {
            return Err(StoreError::CorruptData);
        }
        s.coverage.fleet_ids.insert(FleetId(derived));
    }
    let attack_groups = if launch
        && matches!(
            input,
            Input::Command(Command::World {
                action: WorldAction::LaunchFleet {
                    intent: FleetIntent {
                        attack_group: None,
                        ..
                    },
                    ..
                }
            })
        ) {
        Vec::new()
    } else {
        crate::attack_groups::load(tx, u, input, &owners, selected.all).await?
    };
    let member_ids: Vec<_> = attack_groups
        .iter()
        .flat_map(|g| g.members.iter().map(|f| f.0))
        .collect();
    // A redirected foreign transport keeps this parent in use until delivery.
    // Read its bound flight under the parent location/owner scope for both
    // the quote and the ordered rejection; no foreign economy is needed.
    let abandonment_target = match input {
        Input::Command(Command::World {
            action: WorldAction::AbandonPlanet { body, .. },
        }) => Some(*body),
        _ => selected.abandonment_target,
    };
    let mut fleets: Vec<MissionFleet> = sqlx::query_scalar::<_, serde_json::Value>(
        "SELECT data FROM mission_fleets WHERE universe=$1 AND ((data->>'leg') IN ('Outbound','Holding','Returning') OR id=$2) AND ($3 OR owner=ANY($4) OR id=$2 OR (data->>'leg'='Holding' AND (data->'intent'->'destination'->>'expected_owner')::uuid=ANY($4)) OR (data->'intent'->'destination'->>'expected_owner'=$5 AND data->>'leg' IN ('Outbound','Holding')) OR data->'intent'->'destination'->'coordinates'=ANY($6)
        OR (data->>'leg' IN ('Outbound','Holding') AND data->'intent'->'destination'->>'id'=$7 AND data->'terms'->'intent'->'destination'->>'id'<>$7)) ORDER BY id",
    )
    .bind(u.0)
    .bind(fleet_id)
    .bind(selected.all)
    .bind(&owners)
    .bind(selected.incoming_for.map(|p| p.to_string()))
    .bind(&coordinate_values)
    .bind(abandonment_target.map(|id| id.to_string()))
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?
    .into_iter()
    .map(decode)
    .collect::<Result<_, _>>()?;
    let loaded: BTreeSet<_> = fleets.iter().map(|f| f.id.0).collect();
    let missing: Vec<_> = member_ids
        .into_iter()
        .filter(|id| !loaded.contains(id))
        .collect();
    if !missing.is_empty() {
        let members = sqlx::query_scalar::<_, serde_json::Value>(
            "SELECT data FROM mission_fleets WHERE universe=$1 AND id=ANY($2) ORDER BY id",
        )
        .bind(u.0)
        .bind(missing)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?
        .into_iter()
        .map(decode_supported)
        .collect::<Result<Vec<MissionFleet>, _>>()?;
        fleets.extend(members);
        fleets.sort_by_key(|f| f.id);
    }
    if let (
        Some(input_id),
        Input::Event(ScheduledEvent::FleetLegDue {
            fleet,
            expected_leg: MissionLeg::Outbound,
            ..
        }),
    ) = (input_id, input)
        && fleets
            .iter()
            .any(|f: &MissionFleet| f.id == *fleet && f.intent.mission == Mission::Colonize)
    {
        let id = BodyId(derived_id(input_id, "colony:0"));
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM bodies WHERE id=$1)")
            .bind(id.0)
            .fetch_one(&mut **tx)
            .await
            .map_err(db_error)?;
        if exists {
            return Err(StoreError::CorruptData);
        }
        s.coverage.bodies.insert(id);
    }
    if let Some(input_id) = input_id
        && rules.artifact.world.as_ref().is_some_and(|w| w.moons)
        && matches!(
            input,
            Input::Event(
                ScheduledEvent::FleetLegDue {
                    expected_leg: MissionLeg::Outbound,
                    ..
                } | ScheduledEvent::AttackGroupDue { .. }
            )
        )
    {
        let id = BodyId(derived_id(input_id, "moon:0"));
        let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM bodies WHERE id=$1)")
            .bind(id.0)
            .fetch_one(&mut **tx)
            .await
            .map_err(db_error)?;
        if exists {
            return Err(StoreError::CorruptData);
        }
        s.coverage.bodies.insert(id);
    }
    for f in &fleets {
        if selected.owners.contains(&f.owner) {
            s.coverage.bodies.insert(f.intent.origin);
        }
        if let MissionDestination::Body {
            id, expected_owner, ..
        } = f.intent.destination
            && selected.owners.contains(&expected_owner)
        {
            s.coverage.bodies.insert(id);
        }
    }
    crate::moon_removal::cover_arrival(tx, u, input, &fleets, &mut s).await?;
    let destroyed_moons = crate::moon_removal::load(tx, u, &owners, &fleets, selected.all).await?;
    let missile_id = match input {
        Input::Event(ScheduledEvent::MissileImpact { flight, .. }) => Some(flight.0),
        _ => None,
    };
    let missiles: Vec<MissileFlight> = if launch {
        Vec::new()
    } else {
        sqlx::query_scalar::<_, serde_json::Value>(
        "SELECT data FROM missile_flights WHERE universe=$1 AND (data->>'status'='InFlight' OR id=$2) AND ($3 OR owner=ANY($4) OR id=$2 OR data->'terms'->'intent'->'target'->>'expected_owner'=$5) ORDER BY id"
    ).bind(u.0).bind(missile_id).bind(selected.all).bind(&owners).bind(selected.incoming_for.map(|p|p.to_string())).fetch_all(&mut **tx).await.map_err(db_error)?.into_iter().map(decode).collect::<Result<_,_>>()?
    };
    for f in &missiles {
        s.coverage.bodies.insert(f.terms.intent.target.id);
        s.coverage.bodies.insert(f.terms.interceptor_body);
    }
    if let Input::Command(Command::World {
        action: WorldAction::LaunchMissiles { intent, .. },
    }) = input
    {
        s.coverage.bodies.extend([intent.origin, intent.target.id]);
    }
    let report_ids = match input {
        Input::Command(Command::World { action }) => action.report_ids(),
        _ => vec![],
    };
    let ids: Vec<_> = report_ids.iter().map(|id| id.0).collect();
    let mut reports = BTreeMap::new();
    let mut report_states = vec![];
    if !ids.is_empty() {
        for data in sqlx::query_scalar(
            "SELECT data FROM mission_reports WHERE universe=$1 AND id=ANY($2) ORDER BY id",
        )
        .bind(u.0)
        .bind(&ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?
        {
            let r: MissionReport = decode(data)?;
            reports.insert(r.id, r);
        }
        for row in sqlx::query(
            "SELECT p.report,p.recipient,p.read,p.hidden,p.starred
             FROM mission_report_recipients p WHERE p.report=ANY($1) AND p.recipient=ANY($2) ORDER BY p.report,p.recipient",
        )
        .bind(&ids)
        .bind(&owners)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?
        {
            report_states.push(RecipientReportState {
                report: ReportId(row.try_get("report").map_err(db_error)?),
                recipient: PlayerId(row.try_get("recipient").map_err(db_error)?),
                read: row.try_get("read").map_err(db_error)?,
                hidden: row.try_get("hidden").map_err(db_error)?,
                starred: row.try_get("starred").map_err(db_error)?,
                shared: false,
            });
        }
    }
    let mut covered_reports: BTreeSet<ReportId> = report_ids.into_iter().collect();
    if let (Some(input_id), Some(fleet)) = (input_id, fleet_id) {
        let mut ids: Vec<_> = [
            "Delivered",
            "Returned",
            "Recalled",
            "Harvested",
            "MissionFailed",
            "Colonized",
            "Deployed",
            "ColonizationFailed",
            "Espionage",
            "SpyContact",
            "Combat",
        ]
        .into_iter()
        .map(|kind| derived_id(input_id, &format!("report:{kind}:{fleet}")))
        .collect();
        if fleets.iter().any(|f| {
            f.id.0 == fleet && matches!(f.intent.destination, MissionDestination::Site { .. })
        }) {
            ids.push(derived_id(
                input_id,
                &format!("report:SiteEncounter:{fleet}"),
            ));
        }
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mission_reports WHERE id=ANY($1))")
                .bind(&ids)
                .fetch_one(&mut **tx)
                .await
                .map_err(db_error)?;
        if exists {
            return Err(StoreError::CorruptData);
        }
        covered_reports.extend(ids.into_iter().map(ReportId));
    }
    let mut presence = BTreeMap::new();
    let mut requested_pair = None;
    if let Some(id) = input_id
        && let Some(row) = sqlx::query(
            "SELECT p.data,p.succeeded,c.inline_presence,c.done FROM presence_pairs p
             JOIN commands c ON c.input_id=p.presence_input
             WHERE p.universe=$1 AND (p.presence_input=$2 OR p.gameplay_input=$2)",
        )
        .bind(u.0)
        .bind(id.0)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_error)?
    {
        let link: PresenceLink = decode(row.try_get("data").map_err(db_error)?)?;
        if link.presence == id
            || (row
                .try_get::<bool, _>("inline_presence")
                .map_err(db_error)?
                && !row.try_get::<bool, _>("done").map_err(db_error)?)
        {
            requested_pair = Some(link.clone());
        }
        if row.try_get::<bool, _>("succeeded").map_err(db_error)? {
            presence.insert(link.gameplay, link);
        }
    }
    let secret: Vec<u8> = sqlx::query_scalar("SELECT secret FROM mvp_bootstraps WHERE universe=$1")
        .bind(u.0)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)?;
    #[cfg(feature = "test-support")]
    let secret = if let Some(input_id) = input_id {
        let exists: bool =
            sqlx::query_scalar("SELECT to_regclass('orbit_test_random') IS NOT NULL")
                .fetch_one(&mut **tx)
                .await
                .map_err(db_error)?;
        if exists {
            sqlx::query_scalar::<_, Vec<u8>>(
                "SELECT secret FROM orbit_test_random WHERE input_id=$1",
            )
            .bind(input_id.0)
            .fetch_optional(&mut **tx)
            .await
            .map_err(db_error)?
            .unwrap_or(secret)
        } else {
            secret
        }
    } else {
        secret
    };
    // Scope/entity versions, not a universe revision, validate runtime facts.
    let revision = 0;
    let mut coords: BTreeSet<_> = selected
        .coordinates
        .iter()
        .map(|c| (c.galaxy, c.system, c.position))
        .collect();
    if selected.all {
        let dims = rules
            .artifact
            .universe
            .as_ref()
            .ok_or(StoreError::CorruptData)?;
        for g in 1..=dims.galaxies {
            for system in 1..=dims.systems_per_galaxy {
                for p in 1..=dims.positions_per_system {
                    coords.insert((g, system, p));
                }
            }
        }
    }
    let moons: Vec<MoonGenesis> = sqlx::query_scalar(
        "SELECT data FROM moon_genesis WHERE universe=$1 AND id=ANY($2) ORDER BY id",
    )
    .bind(u.0)
    .bind(&body_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?
    .into_iter()
    .map(decode)
    .collect::<Result<_, _>>()?;
    let colonies: Vec<ColonyGenesis> = if launch {
        Vec::new()
    } else {
        sqlx::query_scalar(
            "SELECT data FROM colony_genesis WHERE universe=$1 AND id=ANY($2) ORDER BY id",
        )
        .bind(u.0)
        .bind(&body_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?
        .into_iter()
        .map(decode)
        .collect::<Result<_, _>>()?
    };
    let mut planet_slots = Vec::new();
    if rules
        .artifact
        .world
        .as_ref()
        .and_then(|w| w.colonization.as_ref())
        .is_some()
    {
        // Load only public occupancy at declared coordinates, without pulling a
        // new occupant's private economy into the original fleet's player scope.
        let coordinates: Vec<_> = coords
            .iter()
            .map(|&(galaxy, system, position)| Coordinates {
                galaxy,
                system,
                position,
            })
            .filter(|c| {
                rules
                    .artifact
                    .universe
                    .as_ref()
                    .is_some_and(|u| u.contains(*c))
            })
            .collect();
        let values: Vec<_> = coordinates
            .iter()
            .map(|c| serde_json::to_value(c).expect("coordinates"))
            .collect();
        let rows = sqlx::query("SELECT c.galaxy,c.system,c.position,b.id,coalesce(h.revision,CASE WHEN b.id IS NULL THEN 0 ELSE 1 END) AS revision FROM jsonb_to_recordset($2) AS c(galaxy integer,system integer,position integer) LEFT JOIN bodies b ON b.universe=$1 AND b.galaxy=c.galaxy AND b.system=c.system AND b.position=c.position AND b.kind='Planet' LEFT JOIN planet_slot_revisions h ON h.universe=$1 AND h.galaxy=c.galaxy AND h.system=c.system AND h.position=c.position ORDER BY c.galaxy,c.system,c.position")
            .bind(u.0).bind(serde_json::Value::Array(values)).fetch_all(&mut **tx).await.map_err(db_error)?;
        for row in rows {
            planet_slots.push(PlanetSlot {
                coordinates: Coordinates {
                    galaxy: row.get::<i32, _>("galaxy") as u32,
                    system: row.get::<i32, _>("system") as u32,
                    position: row.get::<i32, _>("position") as u32,
                },
                occupant: row.get::<Option<uuid::Uuid>, _>("id").map(BodyId),
                revision: row.get("revision"),
            });
        }
    }
    let abandonments: Vec<Abandonment> = sqlx::query_scalar("SELECT data FROM planet_abandonments WHERE universe=$1 AND ($2 OR data->>'owner'=ANY($3) OR data->'coordinates'=ANY($4)) ORDER BY id")
        .bind(u.0).bind(selected.all).bind(&owner_strings).bind(&coordinate_values)
        .fetch_all(&mut **tx).await.map_err(db_error)?.into_iter().map(decode).collect::<Result<_,_>>()?;
    for slot in &mut planet_slots {
        if let Some(t) = abandonments
            .iter()
            .find(|t| t.coordinates == slot.coordinates && !t.released)
        {
            if slot.occupant.is_some() {
                return Err(StoreError::CorruptData);
            }
            slot.occupant = Some(t.body);
        }
    }
    let mut homeworlds = BTreeMap::new();
    for owner in &owners {
        if let Some((id, _)) = crate::bootstrap::viewer_homeworld(tx, u, PlayerId(*owner)).await? {
            homeworlds.insert(PlayerId(*owner), id);
        }
    }
    let mut relationship_owners = owners.clone();
    if selected.incoming_for.is_some() {
        for fleet in fleets.iter().filter(|f| f.leg == MissionLeg::Holding) {
            relationship_owners.push(fleet.owner.0);
        }
        relationship_owners.sort();
        relationship_owners.dedup();
        let visitors: Vec<_> = relationship_owners
            .iter()
            .copied()
            .filter(|p| !owners.contains(p))
            .collect();
        for value in sqlx::query_scalar::<_, serde_json::Value>(
            "SELECT data FROM player_policies WHERE universe=$1 AND id=ANY($2)",
        )
        .bind(u.0)
        .bind(&visitors)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?
        {
            policies.push(decode(value)?);
        }
    }
    let holding_relationships = if (!launch || crate::holding::requires_lock(input))
        && (holding_enabled(rules) || attack_groups_enabled(rules))
    {
        Some(crate::holding::relationships(tx, u, epoch, &relationship_owners).await?)
    } else {
        None
    };
    let gate_uses: Vec<GateUse> = if launch {
        Vec::new()
    } else {
        sqlx::query_scalar::<_, serde_json::Value>(
            "SELECT data FROM jump_gate_uses WHERE universe=$1 AND body=ANY($2) ORDER BY body",
        )
        .bind(u.0)
        .bind(&body_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?
        .into_iter()
        .map(decode)
        .collect::<Result<_, _>>()?
    };
    let depot_supplies: Vec<DepotSupply> = if launch {
        Vec::new()
    } else {
        sqlx::query_scalar::<_, serde_json::Value>("SELECT s.data FROM depot_supplies s JOIN bodies b ON b.id=s.source_planet AND b.universe=s.universe WHERE s.universe=$1 AND s.source_planet=ANY($2) AND s.at_ms>b.checkpoint_at-3600000 ORDER BY s.at_ms,s.id")
        .bind(u.0).bind(&body_ids).fetch_all(&mut **tx).await.map_err(db_error)?.into_iter().map(decode).collect::<Result<_,_>>()?
    };
    let alliance_leaders: Vec<uuid::Uuid> = if launch {
        Vec::new()
    } else {
        sqlx::query_scalar(
            "SELECT leader FROM alliances WHERE universe=$1 AND epoch=$2 AND leader=ANY($3)",
        )
        .bind(u.0)
        .bind(epoch.0)
        .bind(&owners)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?
    };
    let objective_runs = crate::objectives::load(tx, u, epoch, &owners).await?;
    let mission_sites = crate::mission_sites::load(tx, u, epoch, &selected).await?;
    let covered_sites = selected
        .sites
        .iter()
        .copied()
        .chain(mission_sites.keys().copied())
        .collect();
    let machine_players: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT player FROM bot_participation WHERE universe=$1 AND player=ANY($2)",
    )
    .bind(u.0)
    .bind(&owners)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    s.world = Some(WorldFacts {
        keel: Box::pin(crate::keel::facts(tx, u, epoch, &owners)).await?,
        salvage: crate::salvage::sky(tx, u, epoch).await?,
        covered_gate_bodies: if !launch && (jump_gates_enabled(rules) || !gate_uses.is_empty()) {
            body_ids.iter().copied().map(BodyId).collect()
        } else {
            Default::default()
        },
        machine_players: machine_players.into_iter().map(PlayerId).collect(),
        site_fleets_enabled: sqlx::query_scalar(
            "SELECT site_fleets_enabled FROM universe_runtime WHERE universe=$1",
        )
        .bind(s.universe.0)
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)?,
        covered_sites,
        covered_site_players: selected.owners.clone(),
        phalanx: None,
        covered_vacation_players: owners.iter().copied().map(PlayerId).collect(),
        alliance_leaders: (!launch).then(|| alliance_leaders.into_iter().map(PlayerId).collect()),
        holding_relationships,
        covered_depot_sources: if launch {
            BTreeSet::new()
        } else {
            body_ids.iter().copied().map(BodyId).collect()
        },
        homeworlds,
        planet_slots,
        records: WorldRecords {
            destroyed_moons,
            gate_uses: gate_uses.into_iter().map(|g| (g.body, g)).collect(),
            mission_sites,
            objective_runs,
            tutorial_preferences: crate::tutorial::load(tx, u, epoch, &owners).await?,
            moons: moons.into_iter().map(|m| (m.body, m)).collect(),
            attack_groups: attack_groups.into_iter().map(|g| (g.id, g)).collect(),
            depot_supplies: depot_supplies.into_iter().map(|s| (s.id, s)).collect(),
            abandonments: abandonments.into_iter().map(|t| (t.body, t)).collect(),
            missiles: missiles.into_iter().map(|f| (f.id, f)).collect(),
            colonies: colonies.into_iter().map(|c| (c.body, c)).collect(),
            policies: policies.into_iter().map(|x| (x.player, x)).collect(),
            activity: activity.into_iter().map(|x| (x.body, x)).collect(),
            lots: Vec::new(),
            fleets: fleets.into_iter().map(|x| (x.id, x)).collect(),
            debris: debris.into_iter().map(|x| (x.id, x)).collect(),
            reports,
            report_states,
            presence,
        },
        secret: secret.try_into().map_err(|_| StoreError::CorruptData)?,
        covered_players: owners.into_iter().map(PlayerId).collect(),
        covered_coordinates: coords,
        covered_reports,
        requested_pair,
        revision,
    });
    let quantities = catalog_holdings(&s, rules).map_err(|_| StoreError::CorruptData)?;
    s.world
        .as_mut()
        .ok_or(StoreError::CorruptData)?
        .records
        .lots = quantities;
    validate_completed_assets(&s).map_err(|_| StoreError::CorruptData)?;
    Ok(s)
}
pub(crate) async fn put<T: serde::Serialize>(
    tx: &mut Tx<'_>,
    u: UniverseId,
    table: &str,
    id: uuid::Uuid,
    data: &T,
) -> Result<(), StoreError> {
    sqlx::query(&format!("INSERT INTO {table}(universe,id,data) VALUES($1,$2,$3) ON CONFLICT(id) DO UPDATE SET data=excluded.data WHERE {table}.universe=excluded.universe")).bind(u.0).bind(id).bind(sqlx::types::Json(data)).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

pub(crate) async fn viewer_snapshot(
    tx: &mut Tx<'_>,
    universe: UniverseId,
    epoch: Epoch,
    player: PlayerId,
    revision: i64,
    at: i64,
    rules: Ruleset,
) -> Result<ViewerSnapshot, StoreError> {
    let state = load_selected(
        tx,
        universe,
        epoch,
        &rules,
        &Input::Command(Command::RecallFleet {
            fleet: FleetId::default(),
        }),
        None,
        crate::scoped_facts::Selection {
            owners: BTreeSet::from([player]),
            incoming_for: Some(player),
            ..Default::default()
        },
    )
    .await?;
    let destinations = crate::views::public_destinations(tx, universe).await?;
    // Read in the same snapshot as the viewer revision. This is an existence
    // witness, not a persisted counter or a scan of the paginated inbox.
    let unread_report = sqlx::query_scalar::<_, uuid::Uuid>(
        "SELECT r.id FROM mission_report_recipients p JOIN mission_reports r ON r.id=p.report WHERE r.universe=$1 AND p.recipient=$2 AND NOT p.read AND NOT p.hidden LIMIT 1",
    )
    .bind(universe.0)
    .bind(player.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?
    .map(ReportId);
    Ok(ViewerSnapshot {
        homeworld: crate::bootstrap::viewer_homeworld(tx, universe, player).await?,
        unread_report,
        coverage: state.coverage.clone(),
        bodies: state.bodies.values().cloned().collect(),
        inventories: state.inventories.clone(),
        research: state
            .research
            .get(&player)
            .cloned()
            .ok_or(StoreError::CorruptData)?,
        constructions: state.constructions.values().cloned().collect(),
        fleets: Vec::new(),
        reports: Vec::new(),
        progression: None,
        world: Some(state),
        universe,
        epoch,
        player,
        revision,
        at,
        rules,
        destinations,
    })
}
pub(crate) async fn save(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    c: &WorldChanges,
) -> Result<(), StoreError> {
    let world = s.world.as_ref().ok_or(StoreError::CorruptData)?;
    let old = &world.records;
    let u = i.universe;
    crate::objectives::save(tx, i, old, &c.records).await?;
    crate::tutorial::save(tx, i, old, &c.records).await?;
    crate::moon_removal::save(tx, i, old, &c.records).await?;
    for (id, gate) in &c.records.gate_uses {
        if old.gate_uses.get(id) != Some(gate) {
            sqlx::query("INSERT INTO jump_gate_uses(universe,body,data) VALUES($1,$2,$3) ON CONFLICT(body) DO UPDATE SET data=excluded.data")
                .bind(u.0).bind(id.0).bind(sqlx::types::Json(gate)).execute(&mut **tx).await.map_err(db_error)?;
        }
    }
    for (id, supply) in &c.records.depot_supplies {
        if let Some(previous) = old.depot_supplies.get(id) {
            if previous != supply {
                return Err(StoreError::CorruptData);
            }
        } else {
            sqlx::query("INSERT INTO depot_supplies(id,universe,source_planet,at_ms,data) VALUES($1,$2,$3,$4,$5)")
                .bind(id.0).bind(u.0).bind(supply.intent.source_planet.0).bind(supply.at).bind(sqlx::types::Json(supply)).execute(&mut **tx).await.map_err(db_error)?;
        }
    }
    for (id, t) in &c.records.abandonments {
        if old.abandonments.get(id) == Some(t) {
            continue;
        }
        if !old.abandonments.contains_key(id) {
            crate::empire_history::append(tx, t.owner, format!("abandon:{}",t.input), "Abandoned", t.removed_at,
                serde_json::json!({"body":t.body,"coordinates":t.coordinates,"name":s.bodies.get(&t.body).and_then(|b|b.name.clone())}),None).await?;
            for loss in &t.losses {
                // Jobs were terminalized by the engine. Preserve their history,
                // and explicitly remove resident assets inside this transaction.
                for table in [
                    "inventories",
                    "building_levels",
                    "production_settings",
                    "legacy_body_capacities",
                ] {
                    sqlx::query(&format!("DELETE FROM {table} WHERE body=$1"))
                        .bind(loss.id.0)
                        .execute(&mut **tx)
                        .await
                        .map_err(db_error)?;
                }
                sqlx::query("DELETE FROM body_activity WHERE id=$1")
                    .bind(loss.id.0)
                    .execute(&mut **tx)
                    .await
                    .map_err(db_error)?;
                sqlx::query("DELETE FROM colony_genesis WHERE id=$1")
                    .bind(loss.id.0)
                    .execute(&mut **tx)
                    .await
                    .map_err(db_error)?;
                let count =
                    sqlx::query("DELETE FROM bodies WHERE universe=$1 AND id=$2 AND owner=$3")
                        .bind(u.0)
                        .bind(loss.id.0)
                        .bind(t.owner.0)
                        .execute(&mut **tx)
                        .await
                        .map_err(db_error)?;
                if count.rows_affected() != 1 {
                    return Err(StoreError::Conflict);
                }
            }
            sqlx::query("UPDATE collection_heads SET revision=revision+1 WHERE universe=$1 AND kind='owned-bodies' AND key=$2").bind(u.0).bind(t.owner.0).execute(&mut **tx).await.map_err(db_error)?;
        }
        put(tx, u, "planet_abandonments", id.0, t).await?;
        sqlx::query("INSERT INTO planet_slot_revisions VALUES($1,$2,$3,$4,2) ON CONFLICT(universe,galaxy,system,position) DO UPDATE SET revision=planet_slot_revisions.revision+1")
            .bind(u.0).bind(t.coordinates.galaxy as i32).bind(t.coordinates.system as i32).bind(t.coordinates.position as i32).execute(&mut **tx).await.map_err(db_error)?;
    }
    for (id, genesis) in &c.records.moons {
        if !old.moons.contains_key(id) {
            sqlx::query("INSERT INTO moon_genesis(universe,id,parent,data) VALUES($1,$2,$3,$4)")
                .bind(u.0)
                .bind(id.0)
                .bind(genesis.parent.0)
                .bind(sqlx::types::Json(genesis))
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
        } else if old.moons.get(id) != Some(genesis) {
            return Err(StoreError::CorruptData);
        }
    }
    for (id, genesis) in &c.records.colonies {
        if !old.colonies.contains_key(id) {
            sqlx::query("INSERT INTO colony_genesis(universe,id,data) VALUES($1,$2,$3)")
                .bind(u.0)
                .bind(id.0)
                .bind(sqlx::types::Json(genesis))
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
        } else if old.colonies.get(id) != Some(genesis) {
            return Err(StoreError::CorruptData);
        }
    }
    for (x, p) in &c.records.policies {
        if p.lifecycle == PlayerLifecycle::Removed
            && old
                .policies
                .get(x)
                .is_some_and(|old| old.lifecycle != PlayerLifecycle::Removed)
        {
            crate::empire_deletion::remove(tx, i, s, c, *x).await?;
        }
        if old.policies.get(x) != Some(p) {
            put(tx, u, "player_policies", x.0, p).await?;
        }
    }
    for (x, p) in &c.records.activity {
        if old.activity.get(x) != Some(p) {
            put(tx, u, "body_activity", x.0, p).await?;
        }
    }
    if old.lots != c.records.lots {
        let before =
            value_completed_assets_by_owner(&old.lots).map_err(|_| StoreError::CorruptData)?;
        let after = value_completed_assets_by_owner(&c.records.lots)
            .map_err(|_| StoreError::CorruptData)?;
        let changed = world
            .covered_players
            .iter()
            .copied()
            .filter(|owner| {
                before.get(owner).copied().unwrap_or_default()
                    != after.get(owner).copied().unwrap_or_default()
            })
            .collect();
        crate::ranking_scores::save_scores(tx, u, &changed, &after).await?;
    }
    for (id, f) in &c.records.missiles {
        if old.missiles.get(id) != Some(f) {
            sqlx::query("INSERT INTO missile_flights(universe,id,owner,data) VALUES($1,$2,$3,$4) ON CONFLICT(id) DO UPDATE SET data=excluded.data WHERE missile_flights.universe=excluded.universe").bind(u.0).bind(id.0).bind(f.owner.0).bind(sqlx::types::Json(f)).execute(&mut **tx).await.map_err(db_error)?;
        }
    }
    crate::attack_groups::save(tx, i, &old.attack_groups, &c.records).await?;
    for (x, f) in &c.records.fleets {
        if !old.fleets.contains_key(x)
            && let Some(y) = &world.keel
        {
            Box::pin(crate::keel::launch(tx, i, y, f)).await?;
        }
        if !old.fleets.contains_key(x)
            && let Some(angle) = s001::survey_angle(&f.intent)
        {
            crate::salvage::chart::launch(tx, i, f, angle).await?;
        }
        if !old.fleets.contains_key(x)
            && f.owner == vigil_recruiter(i.universe, i.epoch)
            && f.intent.mission == Mission::Attack
        {
            crate::lighthouse::record_launch(tx, i, f).await?;
        }
        if old.fleets.get(x) != Some(f) {
            if old
                .fleets
                .get(x)
                .is_some_and(|before| before.leg == MissionLeg::Outbound)
                && matches!(f.intent.mission, Mission::Hold | Mission::Transport)
            {
                crate::recruitment::settle(tx, i, f, c).await?;
            }
            sqlx::query("INSERT INTO mission_fleets(universe,id,owner,data) VALUES($1,$2,$3,$4) ON CONFLICT(id) DO UPDATE SET data=excluded.data WHERE mission_fleets.universe=excluded.universe").bind(u.0).bind(x.0).bind(f.owner.0).bind(sqlx::types::Json(f)).execute(&mut **tx).await.map_err(db_error)?;
        }
    }
    for (x, p) in &c.records.debris {
        if old.debris.get(x) != Some(p) {
            put(tx, u, "debris_fields", x.0, p).await?;
        }
    }
    for (x, p) in &c.records.presence {
        if old.presence.get(x) != Some(p) {
            let n=sqlx::query("UPDATE presence_pairs SET succeeded=true WHERE universe=$1 AND gameplay_input=$2 AND presence_input=$3 AND data=$4").bind(u.0).bind(x.0).bind(p.presence.0).bind(sqlx::types::Json(p)).execute(&mut **tx).await.map_err(db_error)?;
            if n.rows_affected() != 1 {
                return Err(StoreError::CorruptData);
            }
        }
    }
    for (id, report) in &c.records.reports {
        if old.reports.contains_key(id) {
            continue;
        }
        sqlx::query("INSERT INTO mission_reports(universe,id,event,kind,at_ms,data) VALUES($1,$2,$3,$4,$5,$6)").bind(u.0).bind(id.0).bind(report.event.0).bind(&report.kind).bind(report.at).bind(sqlx::types::Json(report)).execute(&mut **tx).await.map_err(db_error)?;
        let visible = report
            .payloads
            .values()
            .flat_map(report_profile_players)
            .collect::<std::collections::BTreeSet<_>>();
        crate::alliance_identity::capture_report_alliances(
            tx,
            u,
            *id,
            report.at,
            visible.into_iter().collect(),
        )
        .await?;
        crate::empire_history::capture_report(tx, s, c, report).await?;
        crate::salvage::capture(tx, i, world, c, report).await?;
        Box::pin(crate::lighthouse::capture(tx, i, c, report)).await?;
        Box::pin(crate::keel::capture(tx, i, world, c, report)).await?;
        crate::warfare::capture(tx, i, c, report).await?;
        for recipient in report.payloads.keys() {
            let revision:i64=sqlx::query_scalar("UPDATE mission_report_heads SET revision=revision+1 WHERE universe=$1 AND recipient=$2 RETURNING revision").bind(u.0).bind(recipient.0).fetch_one(&mut **tx).await.map_err(db_error)?;
            sqlx::query("INSERT INTO mission_report_recipients(report,recipient,created_revision) VALUES($1,$2,$3)").bind(id.0).bind(recipient.0).bind(revision).execute(&mut **tx).await.map_err(db_error)?;
        }
    }
    let previous: BTreeMap<_, _> = old
        .report_states
        .iter()
        .map(|state| ((state.report, state.recipient), state))
        .collect();
    let changed: Vec<_> = c
        .records
        .report_states
        .iter()
        .filter(|state| previous.get(&(state.report, state.recipient)).copied() != Some(*state))
        .collect();
    let covered = &s
        .world
        .as_ref()
        .ok_or(StoreError::CorruptData)?
        .covered_players;
    if changed
        .iter()
        .any(|state| !covered.contains(&state.recipient))
    {
        return Err(StoreError::CorruptData);
    }
    if !changed.is_empty() {
        let reports: Vec<_> = changed.iter().map(|state| state.report.0).collect();
        let recipients: Vec<_> = changed.iter().map(|state| state.recipient.0).collect();
        let read: Vec<_> = changed.iter().map(|state| state.read).collect();
        let hidden: Vec<_> = changed.iter().map(|state| state.hidden).collect();
        let starred: Vec<_> = changed.iter().map(|state| state.starred).collect();
        sqlx::query("UPDATE mission_report_recipients AS recipient SET read=changes.read,hidden=changes.hidden,starred=changes.starred FROM UNNEST($1::uuid[],$2::uuid[],$3::boolean[],$4::boolean[],$5::boolean[]) AS changes(report,recipient,read,hidden,starred) WHERE recipient.report=changes.report AND recipient.recipient=changes.recipient")
            .bind(&reports).bind(&recipients).bind(&read).bind(&hidden).bind(&starred)
            .execute(&mut **tx).await.map_err(db_error)?;
    }
    sqlx::query("INSERT INTO world_evidence(universe,input,deltas,audits) VALUES($1,$2,$3,$4)")
        .bind(u.0)
        .bind(i.id.0)
        .bind(sqlx::types::Json(&c.score_deltas))
        .bind(sqlx::types::Json(&c.audits))
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    if c.records.destroyed_moons.len() > old.destroyed_moons.len() {
        crate::keel::credit_bell(tx, u, i.epoch).await?;
    }
    Ok(())
}
impl PgStore {
    pub(crate) async fn admit_pair(
        &self,
        pair: ForegroundAction,
    ) -> Result<BoundReceipt, StoreError> {
        self.admit_pair_inner(pair, false, None).await
    }
    pub(crate) async fn admit_machine(
        &self,
        e: CommandEnvelopeV4,
    ) -> Result<BoundReceipt, StoreError> {
        let pair = machine_action(e).map_err(|_| StoreError::Conflict)?;
        self.admit_pair_inner(pair, true, None).await
    }
    pub(crate) async fn admit_pair_inner(
        &self,
        pair: ForegroundAction,
        machine: bool,
        opening_role: Option<(&str, uuid::Uuid)>,
    ) -> Result<BoundReceipt, StoreError> {
        let mut timing = AdmissionTimer::new(
            self.observer.clone(),
            RequestAction::of_v3(&pair.gameplay.command),
            machine,
        );
        // Keep the SQL state machine off callers' stacks. Embedding it in this
        // telemetry wrapper amplifies async poll frames in nested game flows.
        let result =
            Box::pin(self.admit_pair_observed(pair, machine, opening_role, &mut timing)).await;
        if let Err(error) = &result {
            timing.error(error);
        }
        result
    }
    async fn admit_pair_observed(
        &self,
        pair: ForegroundAction,
        machine: bool,
        opening_role: Option<(&str, uuid::Uuid)>,
        timing: &mut AdmissionTimer,
    ) -> Result<BoundReceipt, StoreError> {
        let (mut p, mut g) = pair.validate().map_err(|_| StoreError::Conflict)?;
        let b = pair.gameplay.binding;
        let (mut tx, scoped) = self.begin_admission(b.universe).await?;
        crate::binding::check_read(&mut tx, b).await?;
        if let Some(("recruit", source)) = opening_role {
            crate::recruitment::check_order(&mut tx, b, source, &pair).await?;
        } else if let Some((role, source)) = opening_role {
            crate::opening_bell::authorize_order(&mut tx, b, role).await?;
            if role == "civilian" {
                Box::pin(crate::keel::crew::authorize(&mut tx, b)).await?;
            }
            crate::opening_bell::check_intercept(&mut tx, b, source).await?;
            Box::pin(crate::lighthouse::authorize(&mut tx, b, source)).await?;
            crate::warfare::authorize(&mut tx, b, source).await?;
        }
        let rules = crate::facts::rules(&mut tx, b.universe).await?;
        if !rules.world() {
            return Err(StoreError::UnsupportedProtocol);
        }
        // Social actions authorize under the alliance lock before charging bot
        // participation. Fleet admission must acquire those locks in that order too.
        let alliance_lock = if crate::holding::requires_lock(&Input::Command(g.clone())) {
            let wait = self.timer(RuntimeStage::AdmissionAllianceWait);
            crate::holding::lock(&mut tx, b.universe, b.epoch).await?;
            let hold = self.timer(RuntimeStage::AdmissionAllianceHold);
            let elapsed = wait.elapsed();
            drop(wait);
            Some((elapsed, hold))
        } else {
            None
        };
        if scoped && let Command::World { action } = &g {
            crate::scope_references::lock_fleet_dependencies(&mut tx, b.player, action, false)
                .await?;
        }
        let locked_bot = crate::bots::lock_bot(&mut tx, b.universe, b.player).await?;
        // V7 has one deadline for both halves. Legacy browser pairs used independent
        // v4 IDs and legacy machine pairs used their original, stable transform.
        let gameplay =
            CommandIdentity::parse(pair.gameplay.command_id.0).map_err(StoreError::CommandTime)?;
        let presence =
            CommandIdentity::parse(pair.presence.command_id.0).map_err(StoreError::CommandTime)?;
        let same_pair = match presence {
            CommandIdentity::LegacyV4 => gameplay == CommandIdentity::LegacyV4,
            CommandIdentity::V7 { .. } => {
                paired_presence_id(pair.gameplay.command_id.0) == pair.presence.command_id.0
            }
        };
        if !same_pair {
            crate::command_window::check(&mut tx, pair.gameplay.command_id.0).await?;
            return Err(StoreError::Conflict);
        }
        let pair_hash = hash(&pair);
        if let Some(receipt) = crate::admission::existing_pair(&mut tx, &pair, machine).await? {
            timing.finish(AdmissionOutcome::Replay);
            return Ok(receipt);
        }
        if matches!(
            &g,
            Command::World {
                action: WorldAction::LaunchFleet {
                    intent: FleetIntent {
                        destination: MissionDestination::Site { .. },
                        ..
                    },
                    ..
                }
            }
        ) {
            let enabled: bool = sqlx::query_scalar(
                "SELECT site_fleets_enabled FROM universe_runtime WHERE universe=$1",
            )
            .bind(b.universe.0)
            .fetch_one(&mut *tx)
            .await
            .map_err(db_error)?;
            if !enabled {
                return Err(StoreError::GameRejected(GameError::UnavailableContent));
            }
        }
        if matches!(
            &g,
            Command::World {
                action: WorldAction::ScanPlanet { .. }
            }
        ) {
            crate::phalanx::admit(&mut tx, b.universe, phalanx_enabled).await?;
        }
        if matches!(
            &g,
            Command::World {
                action: WorldAction::JumpShips { .. }
            }
        ) {
            crate::phalanx::admit(&mut tx, b.universe, jump_gates_enabled).await?;
        }
        if matches!(
            &g,
            Command::World {
                action: WorldAction::LaunchFleet {
                    intent: FleetIntent {
                        mission: Mission::DestroyMoon,
                        ..
                    },
                    ..
                }
            }
        ) {
            crate::phalanx::admit(&mut tx, b.universe, moon_destruction_enabled).await?;
        }
        if machine {
            let body = crate::bots::participation_body(&mut tx, b, &g).await?;
            if let Command::World {
                action:
                    WorldAction::RecordForegroundPresence {
                        body: ref mut slot, ..
                    },
            } = p
            {
                *slot = body;
            }
        }
        let runtime = runtime(&mut tx, b.universe).await?;
        let indexed = scoped
            || runtime
                .try_get::<String, _>("executor_mode")
                .map_err(db_error)?
                == "preparing";
        // Keep the legacy declaration for old workers during a rolling upgrade.
        // Registration expands the actor's homeworld and tutorial scopes once.
        let presence_scopes = BTreeSet::from([ScopeKey::Player(b.player)]);
        let (command, inherited) = crate::scope_references::resolve_command(
            &mut tx, b.universe, b.epoch, b.player, g, indexed,
        )
        .await?;
        g = command;
        let mut gameplay_scopes = if indexed {
            crate::scoped_facts::select(
                &mut tx,
                b.universe,
                Actor::Player(b.player),
                &Input::Command(g.clone()),
            )
            .await?
            .scopes()
        } else {
            Default::default()
        };
        gameplay_scopes.extend(inherited);
        let (at, _ordering_hold) = if scoped {
            crate::admission::stamp(&mut tx, b.universe, &gameplay_scopes, self.observer.clone())
                .await?
        } else {
            (
                now(&mut tx)
                    .await?
                    .max(runtime.try_get("frontier").map_err(db_error)?),
                self.timer(RuntimeStage::OrderingHold),
            )
        };
        if scoped
            && let Some(receipt) = crate::admission::existing_pair(&mut tx, &pair, machine).await?
        {
            timing.finish(AdmissionOutcome::Replay);
            return Ok(receipt);
        }
        let recent: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM commands WHERE universe=$1 AND actor=$2 AND at_ms>$3",
        )
        .bind(b.universe.0)
        .bind(b.player.0)
        .bind(at - 60000)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?;
        let limit = self.command_limit(&mut tx, b.universe).await?;
        if recent >= 2 * limit {
            return Err(StoreError::RateLimited);
        }
        crate::bots::charge_locked(
            &mut tx,
            b,
            "command",
            pair.gameplay.command_id.0,
            true,
            locked_bot.as_ref(),
        )
        .await?;
        let pi = InputId(uuid::Uuid::new_v4());
        let gi = InputId(uuid::Uuid::new_v4());
        if let Some(("recruiter", source)) = opening_role {
            sqlx::query("UPDATE s001_lighthouse_orders SET admitted=$2 WHERE source=$1 AND admitted IS NULL").bind(source).bind(gi.0).execute(&mut *tx).await.map_err(db_error)?;
        }
        let body = if let Command::World {
            action: WorldAction::RecordForegroundPresence { body, .. },
        } = &p
        {
            *body
        } else {
            return Err(StoreError::Conflict);
        };
        let log_action = orbit_application::diagnostics::command_action(&g);
        let (presence_sequence, gameplay_sequence): (i64, i64) = if scoped {
            sqlx::query_as("SELECT min(n),max(n) FROM (SELECT nextval($1::regclass) n FROM generate_series(1,2)) reserved")
                .bind(crate::admission::sequence_name(b.universe)).fetch_one(&mut *tx).await.map_err(db_error)?
        } else {
            sqlx::query_as("UPDATE universe_runtime SET next_sequence=next_sequence+2,frontier=$2 WHERE universe=$1 RETURNING next_sequence-2,next_sequence-1")
                .bind(b.universe.0).bind(at).fetch_one(&mut *tx).await.map_err(db_error)?
        };
        for (envelope, command, id, sequence) in [
            (&pair.presence, p, pi, presence_sequence),
            (&pair.gameplay, g, gi, gameplay_sequence),
        ] {
            let input = OrderedInput {
                schema_version: 4,
                id,
                universe: b.universe,
                epoch: b.epoch,
                actor: Actor::Player(b.player),
                at,
                phase: 1,
                sequence,
                protocol: 4,
                profile_hash: rules.hash.clone(),
                payload: Input::Command(command),
            };
            let receipt = Receipt {
                command_id: envelope.command_id,
                epoch: b.epoch,
                admitted_at: at,
                executed_at: None,
                status: ReceiptStatus::Pending,
            };
            sqlx::query("INSERT INTO commands(universe,actor,command_id,input_id,intent_hash,at_ms,sequence,input,receipt,epoch,inline_presence) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)").bind(b.universe.0).bind(b.player.0).bind(envelope.command_id.0).bind(id.0).bind(&pair_hash.0).bind(at).bind(sequence).bind(sqlx::types::Json(&input)).bind(sqlx::types::Json(receipt)).bind(b.epoch.0).bind(id == pi).execute(&mut *tx).await.map_err(db_error)?;
            if id == gi {
                crate::activity::admit(&mut tx, id.0).await?;
            }
            if indexed {
                crate::admission::register(
                    &mut tx,
                    &input,
                    if id == pi {
                        &presence_scopes
                    } else {
                        &gameplay_scopes
                    },
                )
                .await?;
            }
        }
        let link = PresenceLink {
            presence: pi,
            gameplay: gi,
            player: b.player,
            body,
            at,
        };
        sqlx::query("INSERT INTO presence_pairs(universe,presence_input,gameplay_input,data) VALUES($1,$2,$3,$4)").bind(b.universe.0).bind(pi.0).bind(gi.0).bind(sqlx::types::Json(link)).execute(&mut *tx).await.map_err(db_error)?;
        #[cfg(feature = "test-support")]
        self.test_fault("before_pair_admission").await?;
        crate::command_window::check(&mut tx, pair.gameplay.command_id.0).await?;
        let commit_timing = self.timer(RuntimeStage::AdmissionCommit);
        tx.commit().await.map_err(db_error)?;
        let (gameplay_log, presence_log) =
            orbit_application::diagnostics::AdmissionLog::pair(machine, pi, gi);
        let gameplay_log = match alliance_lock {
            Some((wait, hold)) => gameplay_log.with_alliance_lock(wait, hold.elapsed()),
            None => gameplay_log,
        };
        drop(commit_timing);
        timing.finish(AdmissionOutcome::Committed);
        orbit_application::diagnostics::admitted(
            b.universe,
            pair.gameplay.command_id,
            gi,
            log_action,
            gameplay_log,
        );
        orbit_application::diagnostics::admitted(
            b.universe,
            pair.presence.command_id,
            pi,
            "presence",
            presence_log,
        );
        #[cfg(feature = "test-support")]
        self.test_fault("after_pair_admission").await?;
        let mut result = BoundReceipt::new(
            b,
            Receipt {
                command_id: pair.gameplay.command_id,
                epoch: b.epoch,
                admitted_at: at,
                executed_at: None,
                status: ReceiptStatus::Pending,
            },
        );
        result.protocol = 4;
        Ok(result)
    }
    pub(crate) async fn world_snapshot(
        &self,
        b: Binding,
    ) -> Result<ReadSnapshot<(QuoteSnapshot, i64)>, StoreError> {
        self.world_snapshot_query(b, None).await
    }
    pub(crate) async fn world_snapshot_query(
        &self,
        b: Binding,
        query: Option<&WorldQueryKind>,
    ) -> Result<ReadSnapshot<(QuoteSnapshot, i64)>, StoreError> {
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        crate::binding::check_read(&mut tx, b).await?;
        crate::bots::observe(&mut tx, b).await?;
        if let Some(q) = query {
            crate::bots::unmetered_world_query(&mut tx, b, q).await?;
        }
        let snapshot = self.world_snapshot_in_tx(&mut tx, b, query).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(snapshot)
    }
    pub(crate) async fn world_snapshot_in_tx(
        &self,
        tx: &mut Tx<'_>,
        b: Binding,
        query: Option<&WorldQueryKind>,
    ) -> Result<ReadSnapshot<(QuoteSnapshot, i64)>, StoreError> {
        let at = if query.is_some() {
            crate::snapshots::estimate_time(tx, b.universe, b.player).await?
        } else {
            crate::snapshots::safe_time(tx, b.universe, b.player).await?
        };
        let rules = crate::facts::rules(tx, b.universe).await?;
        if !rules.world() {
            return Err(StoreError::UnsupportedProtocol);
        }
        let selected = if let Some(query) = query {
            crate::scoped_facts::select_query(tx, b, query, &rules).await?
        } else {
            crate::scoped_facts::Selection {
                owners: BTreeSet::from([b.player]),
                incoming_for: Some(b.player),
                ..Default::default()
            }
        };
        let state = load_selected(
            tx,
            b.universe,
            b.epoch,
            &rules,
            &Input::Command(Command::RecallFleet {
                fleet: FleetId::default(),
            }),
            None,
            selected,
        )
        .await?;
        let rev =
            sqlx::query_scalar("SELECT revision FROM viewer_heads WHERE universe=$1 AND player=$2")
                .bind(b.universe.0)
                .bind(b.player.0)
                .fetch_one(&mut **tx)
                .await
                .map_err(db_error)?;
        let snapshot = crate::snapshots::wrap(
            tx,
            b.universe,
            b.player,
            (QuoteSnapshot { state, rules, at }, rev),
        )
        .await?;
        Ok(snapshot)
    }
    pub(crate) async fn report_detail(
        &self,
        b: Binding,
        id: ReportId,
    ) -> Result<ReadSnapshot<(ReportDetail4, i64, i64)>, StoreError> {
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        crate::binding::check_read(&mut tx, b).await?;
        crate::bots::observe(&mut tx, b).await?;
        let at = crate::snapshots::safe_time(&mut tx, b.universe, b.player).await?;
        let row=sqlx::query("SELECT r.id,r.kind,r.at_ms,p.read,p.hidden,p.starred,EXISTS(SELECT 1 FROM mission_report_shares s WHERE s.report=r.id AND s.recipient=p.recipient) AS shared,COALESCE(ai.identities,'{}'::jsonb) AS alliance_identities,r.data,r.data->'payloads'->(p.recipient::text) AS preview_payload FROM mission_reports r JOIN mission_report_recipients p ON p.report=r.id LEFT JOIN mission_report_alliances ai ON ai.report=r.id WHERE r.universe=$1 AND r.id=$2 AND p.recipient=$3").bind(b.universe.0).bind(id.0).bind(b.player.0).fetch_optional(&mut *tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
        let r: MissionReport = decode(row.try_get("data").map_err(db_error)?)?;
        let rules = crate::facts::rules(&mut tx, b.universe).await?;
        let identities: PublicPlayerAlliances =
            decode(row.try_get("alliance_identities").map_err(db_error)?)?;
        let mut payload = r
            .payloads
            .get(&b.player)
            .cloned()
            .ok_or(StoreError::CorruptData)?;
        crate::salvage::annotate(&mut tx, b, &r, &mut payload).await?;
        if payload.get("keel").is_some() {
            crate::keel::annotate(&mut tx, b, id, &mut payload).await?;
        }
        crate::warfare::annotate(&mut tx, b, &r, &mut payload).await?;
        let detail = ReportDetail4 {
            player_alliances: visible_report_alliances(&payload, &identities),
            player_names: Default::default(),
            header: header(&row, &rules)?,
            payload,
        };
        let rev =
            sqlx::query_scalar("SELECT revision FROM viewer_heads WHERE universe=$1 AND player=$2")
                .bind(b.universe.0)
                .bind(b.player.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_error)?;
        let snapshot =
            crate::snapshots::wrap(&mut tx, b.universe, b.player, (detail, at, rev)).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(snapshot)
    }
}
pub(crate) fn header(
    row: &sqlx::postgres::PgRow,
    rules: &Ruleset,
) -> Result<ReportHeader4, StoreError> {
    let payload: serde_json::Value = row.try_get("preview_payload").map_err(db_error)?;
    if !payload.is_object() {
        return Err(StoreError::CorruptData);
    }
    let identities: PublicPlayerAlliances =
        decode(row.try_get("alliance_identities").map_err(db_error)?)?;
    Ok(ReportHeader4 {
        player_alliances: visible_report_alliances(&payload, &identities),
        fleet_investment: orbit_application::report_preview::report_investment(
            &payload, "fleet", rules,
        ),
        defense_investment: orbit_application::report_preview::report_investment(
            &payload, "defenses", rules,
        ),
        preview: Some(orbit_application::report_preview(&payload)),
        id: ReportId(row.try_get("id").map_err(db_error)?),
        kind: row.try_get("kind").map_err(db_error)?,
        observed_at: row.try_get("at_ms").map_err(db_error)?,
        read: row.try_get("read").map_err(db_error)?,
        hidden: row.try_get("hidden").map_err(db_error)?,
        starred: row.try_get("starred").map_err(db_error)?,
        shared: row.try_get("shared").map_err(db_error)?,
    })
}

#[cfg(feature = "test-support")]
impl PgStore {
    /// Privileged evaluator read, never exposed by the gameplay router.
    pub async fn lab_fleet_quote(
        &self,
        b: Binding,
        intent: FleetIntent,
    ) -> Result<serde_json::Value, StoreError> {
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        crate::binding::check_read(&mut tx, b).await?;
        let snapshot = self
            .world_snapshot_in_tx(
                &mut tx,
                b,
                Some(&WorldQueryKind::FleetQuote {
                    intent: intent.clone(),
                }),
            )
            .await?;
        let (facts, _) = snapshot.facts;
        let quote = quote_fleet_with_odds(&facts.state, b.player, &intent, facts.at, &facts.rules)
            .map_err(StoreError::GameRejected)?;
        tx.commit().await.map_err(db_error)?;
        serde_json::to_value(quote).map_err(|_| StoreError::CorruptData)
    }
}
