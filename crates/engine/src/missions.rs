//! Single R3 movement state machine, shared by all enabled missions.
use crate::transition::{Fault, invariant, resources};
use crate::*;
use serde_json::json;
use std::collections::BTreeSet;
fn body<'a>(s: &'a GameState, id: BodyId, r: &Ruleset) -> Result<&'a Body, Fault> {
    validate_body(s, id, r)?.ok_or(GameError::NotFound.into())
}
fn sum(r: Resources) -> Result<i64, GameError> {
    r.values()
        .into_iter()
        .try_fold(0i64, |a, n| a.checked_add(n))
        .ok_or(GameError::NumericRange)
}
fn item(s: ShipType) -> CatalogKey {
    CatalogKey::Ship(s)
}
fn target(
    s: &GameState,
    d: &MissionDestination,
    r: &Ruleset,
) -> Result<(Coordinates, Option<PlayerId>), Fault> {
    match d {
        MissionDestination::Site { selection } => {
            let site = world_facts(s)?
                .records
                .mission_sites
                .get(&selection.id)
                .ok_or(GameError::NotFound)?;
            Ok((site.creation.coordinates, None))
        }
        MissionDestination::EmptyPosition { coordinates, .. } => {
            if !r
                .artifact
                .universe
                .as_ref()
                .is_some_and(|u| u.contains(*coordinates))
            {
                return Err(GameError::NotFound.into());
            }
            planet_slot(s, *coordinates)?;
            Ok((*coordinates, None))
        }
        MissionDestination::Body {
            id,
            expected_kind,
            expected_owner,
        } => {
            let b = body(s, *id, r)?;
            if b.kind != *expected_kind || b.owner != *expected_owner {
                return Err(GameError::NotFound.into());
            }
            Ok((b.coordinates, Some(b.owner)))
        }
        MissionDestination::Debris {
            coordinates,
            field_identity,
        } => {
            let w = world_facts(s)?;
            let f = w
                .records
                .debris
                .get(field_identity)
                .filter(|f| f.coordinates == *coordinates && f.marker_present)
                .ok_or(GameError::NoHarvestTarget)?;
            Ok((f.coordinates, None))
        }
    }
}
/// The supported replacement profile uses this coefficient in both flight and presentation.
pub const IMPULSE_UPGRADE_COEFFICIENT: [i64; 2] = [1, 5];
pub const HYPERSPACE_UPGRADE_COEFFICIENT: [i64; 2] = [3, 10];

/// Derive the active propulsion profile from completed research at quotation/launch.
/// Disabling further research does not remove bonuses already earned. Retained
/// artifacts without an upgrade continue using their original combustion terms.
pub fn ship_propulsion(
    rule: &ShipRule,
    research: &ResearchLevels,
) -> Result<(i64, i64), GameError> {
    let level = |key| {
        research
            .levels
            .get(&key)
            .copied()
            .ok_or(GameError::PolicyUnavailable)
    };
    let (base, coefficient, fuel, completed) = match (&rule.hyperspace_drive, &rule.impulse_drive) {
        (Some(upgrade), _) if level(ResearchId::HyperspaceDrive)? >= upgrade.minimum_level => (
            upgrade.base_speed,
            HYPERSPACE_UPGRADE_COEFFICIENT,
            upgrade.fuel,
            level(ResearchId::HyperspaceDrive)?,
        ),
        (_, Some(upgrade)) if level(ResearchId::ImpulseDrive)? >= upgrade.minimum_level => (
            upgrade.base_speed,
            IMPULSE_UPGRADE_COEFFICIENT,
            upgrade.fuel,
            level(ResearchId::ImpulseDrive)?,
        ),
        _ => (
            rule.base_speed,
            rule.drive_coefficient,
            rule.fuel,
            level(rule.drive.unwrap_or(ResearchId::CombustionDrive))?,
        ),
    };
    let multiplier =
        i128::from(coefficient[1]) + i128::from(coefficient[0]) * i128::from(completed);
    let speed = i128::from(base)
        .checked_mul(multiplier)
        .and_then(|value| value.checked_div(i128::from(coefficient[1])))
        .ok_or(GameError::NumericRange)?;
    Ok((
        i64::try_from(speed).map_err(|_| GameError::NumericRange)?,
        fuel,
    ))
}

pub fn fleet_terms(
    intent: &FleetIntent,
    origin: Coordinates,
    target: Coordinates,
    research: &ResearchLevels,
    r: &Ruleset,
) -> Result<FleetTermsData, GameError> {
    flight_terms(intent, origin, target, research, r, true)
}
fn flight_terms(
    intent: &FleetIntent,
    origin: Coordinates,
    target: Coordinates,
    research: &ResearchLevels,
    r: &Ruleset,
    require_capacity: bool,
) -> Result<FleetTermsData, GameError> {
    if !r.world() {
        return Err(GameError::UnavailableContent);
    }
    let p = r
        .artifact
        .universe
        .as_ref()
        .ok_or(GameError::UnavailableContent)?;
    if !p.contains(origin)
        || (!p.contains(target) && crate::s001::survey_angle(intent).is_none())
        || intent.ships.is_empty()
        || intent.ships.len() > r.artifact.ships.len()
        || intent
            .cargo
            .values()
            .iter()
            .any(|n| *n < 0 || n % SCALE != 0)
    {
        return Err(GameError::InvalidInput);
    }
    let mut intent = intent.clone();
    intent.ships.sort_by_key(|s| (s.owner, s.ship_type));
    let mut seen = BTreeSet::new();
    let mut profiles = vec![];
    let (mut capacity, mut probe_capacity) = (0i64, 0i64);
    let level = research
        .levels
        .get(&ResearchId::HyperspaceTechnology)
        .copied()
        .unwrap_or(0);
    let bonus = cargo_bonus_percent(r, level);
    let mut cargo_profile = if cargo_percent_per_level(r).is_some() {
        Some(FlightCargoProfile {
            per_ship: Default::default(),
            harvest_per_recycler: if intent.mission == Mission::Harvest {
                boosted_capacity(RECYCLER_HARVEST_CAPACITY / SCALE, bonus)?
            } else {
                0
            },
        })
    } else {
        None
    };
    let mut speeds = vec![];
    for stack in &intent.ships {
        if stack.count <= 0 || !seen.insert((stack.owner, stack.ship_type)) {
            return Err(GameError::InvalidInput);
        }
        let rule = r
            .artifact
            .ships
            .get(&stack.ship_type)
            .ok_or(GameError::UnavailableContent)?;
        let (speed, fuel) = ship_propulsion(rule, research)?;
        profiles.push((speed, fuel, stack.count));
        speeds.push((stack.ship_type, speed.to_string()));
        let per_ship = boosted_capacity(rule.capacity, bonus)?;
        if let Some(profile) = &mut cargo_profile {
            profile.per_ship.insert(stack.ship_type, per_ship);
        }
        capacity = capacity
            .checked_add(
                stack
                    .count
                    .checked_mul(per_ship)
                    .and_then(|v| v.checked_mul(SCALE))
                    .ok_or(GameError::NumericRange)?,
            )
            .ok_or(GameError::NumericRange)?;
        if stack.ship_type == ShipType::EspionageProbe {
            probe_capacity = stack
                .count
                .checked_mul(5 * SCALE)
                .ok_or(GameError::NumericRange)?;
        }
    }
    let distance = galaxy_distance(origin, target);
    let (duration_ms, fuel) = exact_flight_arithmetic(
        distance,
        &profiles,
        i64::from(intent.speed_percent),
        i64::from(r.speed),
    )?;
    let holding = holding_terms(&intent, research, r)?;
    let holding_fuel = holding.as_ref().map_or(0, |h| h.fuel);
    let fuel = fuel
        .checked_add(holding_fuel)
        .ok_or(GameError::NumericRange)?;
    let maximum_payload = capacity
        .checked_add(probe_capacity)
        .and_then(|v| v.checked_sub(fuel))
        .ok_or(GameError::CargoCapacity)?;
    if require_capacity
        && (maximum_payload < 0 || sum(intent.cargo)? > maximum_payload.min(capacity))
    {
        return Err(GameError::CargoCapacity);
    }
    Ok(FleetTermsData {
        cargo_profile,
        group_revision: None,
        holding,
        intent,
        profile_hash: r.hash.clone(),
        distance,
        speeds,
        duration_ms,
        fuel,
        capacity,
        maximum_payload: maximum_payload.max(0).min(capacity),
        slot_limit: 0,
        terms_hash: Hash(String::new()),
    })
}
/// Read-only flight arithmetic. This contains no launch authorization or terms hash.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FleetEstimate {
    pub estimate: bool,
    pub intent: FleetIntent,
    pub profile_hash: Hash,
    pub duration_ms: i64,
    #[serde(with = "crate::decimal_wire")]
    pub fuel: i64,
    #[serde(with = "crate::decimal_wire")]
    pub capacity: i64,
    #[serde(with = "crate::decimal_wire")]
    pub maximum_payload: i64,
}
pub fn estimate_fleet(
    s: &GameState,
    owner: PlayerId,
    intent: &FleetIntent,
    r: &Ruleset,
) -> Result<FleetEstimate, GameError> {
    let estimate = || -> Result<FleetEstimate, Fault> {
        let origin = body(s, intent.origin, r)?;
        if origin.owner != owner || intent.ships.iter().any(|ship| ship.owner != owner) {
            return Err(GameError::NotOwned.into());
        }
        if !s.coverage.research_players.contains(&owner) {
            return Err(invariant("incomplete estimate research"));
        }
        crate::site_encounter::authorize(s, owner, intent)?;
        let (coordinates, _) = target(s, &intent.destination, r)?;
        let research = s
            .research
            .get(&owner)
            .ok_or_else(|| invariant("missing research"))?;
        validate_research_catalog(research, r)?;
        let terms = flight_terms(intent, origin.coordinates, coordinates, research, r, false)?;
        Ok(FleetEstimate {
            estimate: true,
            intent: terms.intent,
            profile_hash: terms.profile_hash,
            duration_ms: terms.duration_ms,
            fuel: terms.fuel,
            capacity: terms.capacity,
            maximum_payload: terms.maximum_payload,
        })
    };
    match estimate() {
        Ok(estimate) => Ok(estimate),
        Err(Fault::Game(error)) => Err(error),
        Err(Fault::Invariant(_)) => Err(GameError::PolicyUnavailable),
    }
}

/// Concurrent mission slots unlocked by completed computer technology.
pub fn fleet_slot_limit(computer_level: u32) -> i64 {
    1 + i64::from(computer_level)
}

pub fn quote_fleet(
    s: &GameState,
    owner: PlayerId,
    intent: &FleetIntent,
    at: Timestamp,
    r: &Ruleset,
) -> Result<FleetTerms, GameError> {
    match quote_inner(s, owner, intent, at, r) {
        Ok(q) => Ok(q.seal()),
        Err(Fault::Game(e)) => Err(e),
        Err(Fault::Invariant(_)) => Err(GameError::PolicyUnavailable),
    }
}
fn quote_inner(
    s: &GameState,
    owner: PlayerId,
    intent: &FleetIntent,
    at: Timestamp,
    r: &Ruleset,
) -> Result<FleetTermsData, Fault> {
    let b = body(s, intent.origin, r)?;
    if b.owner != owner {
        return Err(GameError::NotOwned.into());
    }
    let w = world_facts(s)?;
    validate_completed_assets(s)?;
    if !s.coverage.inventory_owners.contains(&(b.id, owner))
        || !s.coverage.research_players.contains(&owner)
        || !w.covered_players.contains(&owner)
    {
        return Err(invariant("incomplete fleet coverage"));
    }
    crate::site_encounter::authorize(s, owner, intent)?;
    let survey = crate::s001::survey_angle(intent);
    let (coords, target_owner) = if let Some(angle) = survey {
        let sky = w.salvage.as_ref().ok_or(GameError::UnavailableContent)?;
        if w.machine_players.contains(&owner)
            || !(sky.first_angle..=sky.first_angle + 1).contains(&angle)
        {
            return Err(GameError::UnavailableContent.into());
        }
        (
            Coordinates {
                galaxy: 1,
                system: 101,
                position: angle,
            },
            None,
        )
    } else {
        target(s, &intent.destination, r)?
    };
    if matches!(intent.destination, MissionDestination::Site { .. }) {
        check_site_attack_eligibility(s, owner, at, r)?;
    } else {
        if survey.is_some() {
            crate::policy::check_survey_eligibility(s, owner, at, r)?;
        } else {
            let target_body = match intent.destination {
                MissionDestination::Body { id, .. } => Some(id),
                _ => None,
            };
            crate::s001::target_eligibility(
                s,
                owner,
                target_body,
                target_owner,
                intent.mission,
                at,
                r,
            )?;
        }
    }
    if intent.mission == Mission::Hold
        && !matches!(
            intent.destination,
            MissionDestination::Body {
                expected_kind: BodyKind::Planet | BodyKind::Moon,
                ..
            }
        )
    {
        return Err(GameError::BodyKindNotAllowed.into());
    }
    if matches!(intent.destination,MissionDestination::Body{id,..} if id==b.id) {
        return Err(GameError::InvalidInput.into());
    }
    match (intent.mission, &intent.destination) {
        (
            Mission::Colonize,
            MissionDestination::EmptyPosition {
                coordinates,
                slot_revision,
            },
        ) => {
            let slot = planet_slot(s, *coordinates)?;
            if slot.occupant.is_some() {
                return Err(GameError::PositionOccupied.into());
            }
            if slot.revision != *slot_revision {
                return Err(GameError::QuoteChanged.into());
            }
            if !colony_position_unlocked(completed_astrophysics(s, owner)?, coordinates.position) {
                return Err(GameError::PrerequisiteMissing.into());
            }
            if !intent
                .ships
                .iter()
                .any(|x| x.ship_type == ShipType::ColonyShip && x.count > 0)
            {
                return Err(GameError::InsufficientShips.into());
            }
        }
        (
            Mission::DestroyMoon,
            MissionDestination::Body {
                id,
                expected_kind: BodyKind::Moon,
                ..
            },
        ) => {
            if !intent
                .ships
                .iter()
                .any(|ship| ship.ship_type == ShipType::Dreadnought && ship.count > 0)
            {
                return Err(GameError::InsufficientShips.into());
            }
            if !w.records.moons.contains_key(id) {
                return Err(invariant("missing destruction target genesis"));
            }
        }
        (Mission::DestroyMoon, _) => return Err(GameError::BodyKindNotAllowed.into()),
        (Mission::Espionage, MissionDestination::EmptyPosition { .. }) if survey.is_some() => {}
        (Mission::Attack, MissionDestination::Site { .. }) => {}
        (Mission::Harvest, MissionDestination::Debris { .. })
            if intent
                .ships
                .iter()
                .any(|x| x.ship_type == ShipType::Recycler && x.count > 0) => {}
        (
            Mission::Transport | Mission::Attack | Mission::Deploy | Mission::Hold,
            MissionDestination::Body { .. },
        ) => {}
        (Mission::Espionage, MissionDestination::Body { .. })
            if intent
                .ships
                .iter()
                .any(|x| x.ship_type == ShipType::EspionageProbe && x.count > 0) => {}
        _ => return Err(GameError::InvalidInput.into()),
    }
    let research = s
        .research
        .get(&owner)
        .ok_or_else(|| invariant("missing research"))?;
    validate_research_catalog(research, r)?;
    // Validate capacity against the fixed minimum before allocating variable cargo.
    let mut manifest = intent.clone();
    if let Some(fill) = &intent.cargo_fill {
        manifest.cargo = fill.minimum;
    }
    let mut q = fleet_terms(&manifest, b.coordinates, coords, research, r)?;
    q.slot_limit = fleet_slot_limit(
        *research
            .levels
            .get(&ResearchId::ComputerTechnology)
            .ok_or_else(|| invariant("missing computer"))?,
    );
    if w.records
        .fleets
        .values()
        .filter(|f| f.owner == owner && f.active())
        .count() as i64
        >= q.slot_limit
    {
        return Err(GameError::NoFleetSlot.into());
    }
    for x in &intent.ships {
        if x.owner != owner {
            return Err(GameError::NotOwned.into());
        }
        let available = s
            .inventories
            .iter()
            .find(|v| {
                v.body == b.id && v.owner == owner && v.item == ManufacturedItem::Ship(x.ship_type)
            })
            .map_or(0, |v| v.count);
        if x.count > available {
            return Err(GameError::InsufficientShips.into());
        }
    }
    let available = settle_production(s, b, at, r)?.amounts;
    if let Some(fill) = &intent.cargo_fill {
        q.intent.cargo = crate::fleet_cargo::load(fill, available, q.fuel, q.maximum_payload)?;
    }
    if intent.mission == Mission::Colonize {
        resources(
            q.intent.cargo,
            Resources::from_values([500 * SCALE, 500 * SCALE, 0]),
            true,
        )?;
    }
    let cost = resources(
        q.intent.cargo,
        Resources {
            deuterium: q.fuel,
            ..Resources::default()
        },
        true,
    )?;
    resources(available, cost, false)?;
    let arrival = deadline(at, q.duration_ms)?;
    let departure = match q.holding.as_ref().filter(|h| h.duration_ms > 0) {
        Some(h) => deadline(arrival, h.duration_ms)?,
        None => arrival,
    };
    deadline(departure, q.duration_ms)?;
    q.group_revision = crate::attack_groups::validate_join(s, owner, intent, at, q.duration_ms, r)?;
    Ok(q)
}
pub(crate) fn inventory(
    c: &mut ChangeSet,
    s: &GameState,
    b: BodyId,
    owner: PlayerId,
    ship: ShipType,
    n: i64,
) -> Result<(), Fault> {
    let key = ManufacturedItem::Ship(ship);
    let old = c
        .inventories
        .iter()
        .find(|v| v.body == b && v.owner == owner && v.item == key)
        .or_else(|| {
            s.inventories
                .iter()
                .find(|v| v.body == b && v.owner == owner && v.item == key)
        });
    let count = old
        .map_or(0, |v| v.count)
        .checked_add(n)
        .filter(|n| *n >= 0)
        .ok_or(GameError::InsufficientShips)?;
    let revision = old
        .map_or(Some(0), |v| v.revision.checked_add(1))
        .ok_or(GameError::NumericRange)?;
    c.inventories
        .retain(|v| !(v.body == b && v.owner == owner && v.item == key));
    c.inventories.push(InventoryStack {
        body: b,
        owner,
        item: key,
        count,
        revision,
    });
    Ok(())
}
fn credit(
    c: &mut ChangeSet,
    s: &GameState,
    id: BodyId,
    cargo: Resources,
    at: Timestamp,
    r: &Ruleset,
) -> Result<(), Fault> {
    let mut b = c
        .bodies
        .iter()
        .find(|b| b.id == id)
        .unwrap_or(body(s, id, r)?)
        .clone();
    b.checkpoint = settle_production(s, &b, at, r)?;
    b.checkpoint.amounts = resources(b.checkpoint.amounts, cargo, true)?;
    b.revision = b.revision.checked_add(1).ok_or(GameError::NumericRange)?;
    c.affected_viewers.insert(b.owner);
    c.bodies.retain(|x| x.id != id);
    c.bodies.push(b);
    Ok(())
}
/// Policy and public body activity produced by one authenticated gesture.
pub enum ForegroundActivity {
    Recorded {
        policy: PlayerPolicy,
        activity: Option<BodyActivity>,
    },
    Rejected(GameError),
}

pub fn foreground_activity(
    s: &GameState,
    owner: PlayerId,
    signal_body: Option<BodyId>,
    id: InputId,
    at: Timestamp,
    rules: &Ruleset,
) -> Result<ForegroundActivity, InvariantError> {
    let records = &world_facts(s)?.records;
    let mut policy = records
        .policies
        .get(&owner)
        .ok_or_else(|| InvariantError("missing player policy".into()))?
        .clone();
    if policy.lifecycle == PlayerLifecycle::Removed {
        return Ok(ForegroundActivity::Rejected(GameError::NotFound));
    }
    let mut activity = None;
    if let Some(body) = signal_body {
        if s.coverage.owned_body_players.contains(&owner)
            && s.bodies.get(&body).is_none_or(|b| b.owner != owner)
        {
            return Ok(ForegroundActivity::Rejected(GameError::NotOwned));
        }
        let Some(b) = validate_body(s, body, rules)? else {
            return Ok(ForegroundActivity::Rejected(GameError::NotFound));
        };
        if b.owner != owner {
            return Ok(ForegroundActivity::Rejected(GameError::NotOwned));
        }
        if records
            .activity
            .get(&body)
            .is_none_or(|prior| prior.last_signal_at <= at)
        {
            activity = Some(BodyActivity {
                body,
                last_signal_at: at,
                cause: ActivityCause::Foreground,
                input: id,
            });
        }
    }
    policy.last_presence_at = policy.last_presence_at.max(at);
    let Some(revision) = policy.revision.checked_add(1) else {
        return Ok(ForegroundActivity::Rejected(GameError::NumericRange));
    };
    policy.revision = revision;
    Ok(ForegroundActivity::Recorded { policy, activity })
}

pub(crate) fn signal(w: &mut WorldRecords, id: BodyId, i: &OrderedInput, cause: ActivityCause) {
    if w.activity.get(&id).is_none_or(|a| a.last_signal_at <= i.at) {
        w.activity.insert(
            id,
            BodyActivity {
                body: id,
                last_signal_at: i.at,
                cause,
                input: i.id,
            },
        );
    }
}
pub(crate) fn mission_report(
    w: &mut WorldRecords,
    i: &OrderedInput,
    f: &MissionFleet,
    kind: &str,
    payloads: std::collections::BTreeMap<PlayerId, serde_json::Value>,
) {
    let id = ReportId(derived_id(i.id, &format!("report:{kind}:{}", f.id)));
    w.reports.insert(
        id,
        MissionReport {
            id,
            event: i.id,
            kind: kind.into(),
            at: i.at,
            fleet: Some(f.id),
            rules_hash: i.profile_hash.clone(),
            payloads,
        },
    );
}
/// Planet-only payloads retain their historical bytes for journal replay.
/// Moon operations add only the endpoint facts that legacy readers could not infer.
pub(crate) fn with_moon_endpoints(
    s: &GameState,
    f: &MissionFleet,
    mut payload: serde_json::Value,
) -> serde_json::Value {
    if s.bodies
        .get(&f.intent.origin)
        .is_some_and(|b| b.kind == BodyKind::Moon)
    {
        payload["origin_kind"] = json!(BodyKind::Moon);
    }
    if matches!(
        f.intent.destination,
        MissionDestination::Body {
            expected_kind: BodyKind::Moon,
            ..
        }
    ) {
        payload["target_kind"] = json!(BodyKind::Moon);
    }
    payload
}

fn own_report_payload(
    s: &GameState,
    i: &OrderedInput,
    f: &MissionFleet,
    kind: &str,
) -> serde_json::Value {
    with_moon_endpoints(
        s,
        f,
        json!({"kind":kind,"fleet":f.id,"origin":f.intent.origin,"destination":f.intent.destination,"origin_coordinates":f.origin_coordinates,"destination_coordinates":f.destination_coordinates,"cargo":wire_resources(f.cargo),"ships":f.ships.iter().map(|s|json!({"ship_type":s.ship_type,"count":s.count.to_string()})).collect::<Vec<_>>(),"at":i.at}),
    )
}
pub(crate) fn own_report(
    s: &GameState,
    w: &mut WorldRecords,
    i: &OrderedInput,
    f: &MissionFleet,
    kind: &str,
) {
    mission_report(
        w,
        i,
        f,
        kind,
        std::collections::BTreeMap::from([(f.owner, own_report_payload(s, i, f, kind))]),
    );
}
pub(crate) fn schedule(c: &mut ChangeSet, i: &OrderedInput, f: &MissionFleet) {
    c.events.push(NewEvent {
        id: InputId(derived_id(i.id, &format!("leg:{}:{}", f.id, f.generation))),
        at: f.due_at,
        event: ScheduledEvent::FleetLegDue {
            fleet: f.id,
            generation: f.generation,
            expected_leg: f.leg,
        },
    });
}
fn is_probe_only_espionage(f: &MissionFleet) -> bool {
    // Use the launch manifest so losing an escort does not silence its return report.
    f.intent.mission == Mission::Espionage
        && f.intent
            .ships
            .iter()
            .all(|s| s.ship_type == ShipType::EspionageProbe)
}
fn terminal_return(
    c: &mut ChangeSet,
    s: &GameState,
    w: &mut WorldRecords,
    i: &OrderedInput,
    f: &mut MissionFleet,
    r: &Ruleset,
) -> Result<(), Fault> {
    let home = body(s, f.intent.origin, r)
        .map_err(|_| invariant("missing committed return identity; flight retained"))?;
    if home.owner != f.owner {
        return Err(invariant("return ownership changed; flight retained"));
    }
    credit(c, s, home.id, f.cargo, i.at, r)?;
    for x in &f.ships {
        inventory(c, s, home.id, f.owner, x.ship_type, x.count)?;
        let lots = take_asset_quantity(
            &mut w.lots,
            f.owner,
            item(x.ship_type),
            &AssetLocation::Fleet(f.id),
            x.count,
            Some(AssetLocation::Body(home.id)),
        )?;
        w.lots.extend(lots);
    }
    if let MissionDestination::Debris { field_identity, .. } = f.intent.destination {
        let field = w
            .debris
            .get_mut(&field_identity)
            .ok_or_else(|| invariant("missing harvest reference"))?;
        field.revision = field
            .revision
            .checked_add(1)
            .ok_or(GameError::NumericRange)?;
    }
    crate::site_encounter::settle_reference(w, i, f)?;
    f.leg = MissionLeg::Returned;
    signal(w, home.id, i, ActivityCause::Return);
    if !is_probe_only_espionage(f) || crate::s001::survey_angle(&f.intent).is_some() {
        own_report(s, w, i, f, "Returned");
    }
    Ok(())
}
pub(crate) fn resolve(
    s: &GameState,
    i: &OrderedInput,
    r: &Ruleset,
    format: TransitionFormat,
) -> Result<ChangeSet, Fault> {
    if i.schema_version != 4
        || i.protocol != 4
        || s.universe != i.universe
        || s.epoch != i.epoch
        || s.profile_hash != r.hash
        || i.profile_hash != r.hash
        || !(0..=MAX_WIRE_MS).contains(&i.at)
        || i.phase
            != if matches!(i.payload, Input::Event(_)) {
                0
            } else {
                1
            }
    {
        return Err(invariant("invalid R3 binding"));
    }
    if let Input::Command(Command::World {
        action:
            WorldAction::ScanPlanet {
                source_moon,
                target_planet,
            },
    }) = &i.payload
    {
        return crate::phalanx_command::resolve(s, i, r, *source_moon, *target_planet);
    }
    let historical_prices = format != TransitionFormat::Current;
    let facts = world_facts(s)?;
    validate_completed_assets(s)?;
    let mut w = facts.records.clone();
    let mut c = ChangeSet::new(s, i, r);
    let mut audits = vec![];
    if let Input::Command(command) = &i.payload {
        let Actor::Player(owner) = i.actor else {
            return Err(invariant("command actor"));
        };
        if w.policies
            .get(&owner)
            .is_some_and(|p| p.lifecycle == PlayerLifecycle::Removed)
        {
            return Err(GameError::NotFound.into());
        }
        if !matches!(
            command,
            Command::World {
                action: WorldAction::RecordForegroundPresence { .. }
            }
        ) {
            let link = w
                .presence
                .get(&i.id)
                .ok_or(GameError::PresenceUnavailable)?;
            if link.player != owner || link.at != i.at {
                return Err(GameError::PresenceUnavailable.into());
            }
            let expected_body = match command {
                Command::World {
                    action: WorldAction::JumpShips { intent, .. },
                } => Some(intent.source),
                Command::SetProduction { body, .. }
                | Command::StartUpgrade { body, .. }
                | Command::StartDemolition { body, .. }
                | Command::StartManufacture { body, .. } => Some(*body),
                Command::StartResearch { host, .. } => Some(*host),
                Command::CancelConstruction { operation } => {
                    s.constructions.get(operation).map(|op| op.body)
                }
                Command::CancelResearch { operation } => {
                    s.research_operations.get(operation).map(|op| op.host)
                }
                Command::World {
                    action: WorldAction::SupplyHoldingFleet { intent, .. },
                } => Some(intent.source_planet),
                Command::World {
                    action: WorldAction::ScrapMissiles { body, .. },
                } => Some(*body),
                Command::World {
                    action: WorldAction::LaunchMissiles { intent, .. },
                } => Some(intent.origin),
                Command::World {
                    action:
                        WorldAction::RenamePlanet { body, .. } | WorldAction::AbandonPlanet { body, .. },
                } => Some(*body),
                Command::World {
                    action: WorldAction::LaunchFleet { intent, .. },
                } => Some(intent.origin),
                Command::World {
                    action: WorldAction::RecallMission { fleet },
                } => w.fleets.get(fleet).map(|f| f.intent.origin),
                _ => None,
            };
            if link.body != expected_body {
                return Err(GameError::PresenceUnavailable.into());
            }
            let p = w
                .policies
                .get(&owner)
                .ok_or_else(|| invariant("missing actor policy"))?;
            if !matches!(
                command,
                Command::World {
                    action: WorldAction::MarkReportRead { .. }
                        | WorldAction::MarkReportsRead { .. }
                        | WorldAction::ArchiveReport { .. }
                        | WorldAction::SetReportHidden { .. }
                        | WorldAction::SetReportsHidden { .. }
                        | WorldAction::SetReportStarred { .. }
                }
            ) {
                p.require_gameplay(i.at)?;
                if p.vacation.is_active()
                    && !matches!(
                        command,
                        Command::World {
                            action: WorldAction::RenamePlanet { .. }
                                | WorldAction::ExitVacation
                                | WorldAction::RequestEmpireDeletion
                                | WorldAction::CancelEmpireDeletion
                        }
                    )
                {
                    return Err(GameError::ActorVacation.into());
                }
                if p.lifecycle == PlayerLifecycle::Removed
                    || (p.lifecycle == PlayerLifecycle::DeletionDraining
                        && !matches!(
                            command,
                            Command::World {
                                action: WorldAction::RecallMission { .. }
                            }
                        ))
                {
                    return Err(GameError::ActorDraining.into());
                }
            }
        }
    } else if i.actor != Actor::Scheduler {
        return Err(invariant("event actor"));
    }
    match &i.payload {
        Input::Command(Command::World {
            action:
                WorldAction::JumpShips {
                    intent,
                    expected_terms_hash,
                },
        }) => {
            crate::jump_gates::jump(s, i, r, intent, expected_terms_hash, &mut c, &mut w)?;
        }
        Input::Command(Command::World {
            action: WorldAction::ReviewProductionSettings,
        }) => {
            let Actor::Player(player) = i.actor else {
                return Err(GameError::InvalidInput.into());
            };
            if !can_review_production(s, player) {
                return Err(GameError::PrerequisiteMissing.into());
            }
        }
        Input::Command(Command::World {
            action: WorldAction::OpenTutorial,
        }) => {}
        Input::Command(Command::World {
            action: WorldAction::SetTutorialPresentation { beginner },
        }) => {
            let Actor::Player(player) = i.actor else {
                return Err(GameError::InvalidInput.into());
            };
            let preference = w
                .tutorial_preferences
                .get_mut(&player)
                .ok_or(GameError::UnavailableContent)?;
            if *beginner && facts.machine_players.contains(&player) {
                return Err(GameError::InvalidInput.into());
            }
            preference.beginner = *beginner;
            c.affected_viewers.insert(player);
        }
        Input::Command(Command::World {
            action: action @ (WorldAction::EnterVacation | WorldAction::ExitVacation),
        }) => {
            crate::vacation::change(
                s,
                i,
                r,
                &mut w,
                &mut c,
                matches!(action, WorldAction::EnterVacation),
            )?;
        }
        Input::Command(Command::World {
            action: WorldAction::RequestEmpireDeletion | WorldAction::CancelEmpireDeletion,
        }) => {
            crate::empire_deletion::request(
                s,
                i,
                &mut w,
                &mut c,
                matches!(
                    i.payload,
                    Input::Command(Command::World {
                        action: WorldAction::CancelEmpireDeletion
                    })
                ),
            )?;
        }
        Input::Event(ScheduledEvent::EmpireDeletionDue { player }) => {
            crate::empire_deletion::finalize(s, i, &mut w, &mut c, *player, &mut audits)?;
        }
        Input::Command(Command::World {
            action:
                action @ (WorldAction::CreateAttackGroup { .. }
                | WorldAction::InviteAttackGroup { .. }
                | WorldAction::RevokeAttackGroupInvitation { .. }),
        }) => {
            crate::attack_groups::command(s, i, action, r, &mut c, &mut w)?;
        }
        Input::Event(ScheduledEvent::AttackGroupDue { .. }) => {
            crate::attack_groups::arrive(s, i, r, &mut c, &mut w, &mut audits)?;
        }
        Input::Command(Command::World {
            action:
                WorldAction::SupplyHoldingFleet {
                    intent,
                    expected_terms_hash,
                },
        }) => {
            crate::holding::supply(s, i, intent, expected_terms_hash, r, &mut c, &mut w)?;
        }
        Input::Command(Command::World {
            action:
                WorldAction::AbandonPlanet {
                    body,
                    expected_terms_hash,
                },
        }) => {
            crate::abandonment::abandon(s, i, r, *body, expected_terms_hash, &mut c, &mut w)?;
        }
        Input::Event(ScheduledEvent::AbandonedSlotDue { body, .. }) => {
            if let Some(t) = w.abandonments.get_mut(body)
                && t.release_at == i.at
                && !t.released
            {
                t.released = true;
                c.affected_viewers.insert(t.owner);
            }
        }
        Input::Command(Command::World {
            action: WorldAction::LaunchMissiles { .. } | WorldAction::ScrapMissiles { .. },
        })
        | Input::Event(ScheduledEvent::MissileImpact { .. }) => {
            crate::missiles::resolve(s, i, r, &mut c, &mut w, &mut audits)?;
        }
        Input::Command(Command::World {
            action: WorldAction::RenamePlanet { body, name },
        }) => {
            let renamed = crate::planet_names::rename_body(s, i.actor, *body, name)?;
            c.affected_viewers.insert(renamed.owner);
            c.bodies.push(renamed);
        }
        Input::Command(Command::World {
            action:
                WorldAction::RecordForegroundPresence {
                    body: signal_body, ..
                },
        }) => {
            let Actor::Player(owner) = i.actor else {
                return Err(invariant("presence actor"));
            };
            match foreground_activity(s, owner, *signal_body, i.id, i.at, r)? {
                ForegroundActivity::Recorded { policy, activity } => {
                    w.policies.insert(owner, policy);
                    if let Some(activity) = activity {
                        w.activity.insert(activity.body, activity);
                    }
                }
                ForegroundActivity::Rejected(error) => return Err(error.into()),
            }
            if let Some(link) = &facts.requested_pair {
                if link.presence != i.id
                    || link.player != owner
                    || link.at != i.at
                    || link.body != *signal_body
                {
                    return Err(invariant("inconsistent presence pair"));
                }
                w.presence.insert(link.gameplay, link.clone());
            }
            c.affected_viewers.insert(owner);
        }
        Input::Command(Command::World {
            action:
                WorldAction::LaunchFleet {
                    intent,
                    expected_terms_hash,
                },
        }) => {
            let Actor::Player(owner) = i.actor else {
                return Err(invariant("launch actor"));
            };
            if w.presence[&i.id].body != Some(intent.origin) {
                return Err(GameError::PresenceUnavailable.into());
            }
            let q = quote_inner(s, owner, intent, i.at, r)?;
            let q = crate::fleet_cargo::authorize(q, intent, expected_terms_hash, format)?;
            let intent = &q.intent;
            let origin = body(s, intent.origin, r)?;
            let (coords, target_owner) = if let Some(angle) = crate::s001::survey_angle(intent) {
                (
                    Coordinates {
                        galaxy: 1,
                        system: 101,
                        position: angle,
                    },
                    None,
                )
            } else {
                target(s, &intent.destination, r)?
            };
            let id = FleetId(derived_id(i.id, "mission:0"));
            if w.fleets.contains_key(&id) {
                return Err(invariant("duplicate fleet identity"));
            }
            let mut b = origin.clone();
            b.checkpoint = settle_production(s, &b, i.at, r)?;
            b.checkpoint.amounts = resources(
                b.checkpoint.amounts,
                resources(
                    intent.cargo,
                    Resources {
                        deuterium: q.fuel,
                        ..Resources::default()
                    },
                    true,
                )?,
                false,
            )?;
            b.revision = b.revision.checked_add(1).ok_or(GameError::NumericRange)?;
            c.bodies.push(b);
            for x in &q.intent.ships {
                inventory(&mut c, s, origin.id, owner, x.ship_type, -x.count)?;
                let lots = take_asset_quantity(
                    &mut w.lots,
                    owner,
                    item(x.ship_type),
                    &AssetLocation::Body(origin.id),
                    x.count,
                    Some(AssetLocation::Fleet(id)),
                )?;
                w.lots.extend(lots);
            }
            let f = MissionFleet {
                raid: None,
                return_reason: None,
                id,
                owner,
                intent: q.intent.clone(),
                origin_coordinates: origin.coordinates,
                destination_coordinates: coords,
                ships: q
                    .intent
                    .ships
                    .iter()
                    .map(|x| ShipStack {
                        owner: x.owner,
                        ship_type: x.ship_type,
                        count: x.count,
                    })
                    .collect(),
                cargo: intent.cargo,
                launched_at: i.at,
                due_at: deadline(i.at, q.duration_ms)?,
                generation: 0,
                leg: MissionLeg::Outbound,
                revision: 0,
                authorization: MissionAuthorization {
                    actor: owner,
                    target_owner,
                    at: i.at,
                    input: i.id,
                    policy_hash: r.hash.clone(),
                },
                terms: q,
            };
            if let MissionDestination::Debris { field_identity, .. } = f.intent.destination {
                let field = w
                    .debris
                    .get_mut(&field_identity)
                    .ok_or_else(|| invariant("missing field"))?;
                field.revision = field
                    .revision
                    .checked_add(1)
                    .ok_or(GameError::NumericRange)?;
            }
            crate::site_encounter::accept(&mut w, i, &f)?;
            signal(&mut w, origin.id, i, ActivityCause::Launch);
            if f.intent.attack_group.is_none() {
                schedule(&mut c, i, &f);
            }
            c.affected_viewers.insert(owner);
            if let Some(owner) = target_owner {
                c.affected_viewers.insert(owner);
            }
            w.fleets.insert(id, f.clone());
            if f.intent.attack_group.is_some() {
                crate::attack_groups::join(i, &f, &mut c, &mut w)?;
            }
        }
        Input::Command(Command::World {
            action: WorldAction::RecallMission { fleet },
        }) => {
            let mut f = w.fleets.get(fleet).ok_or(GameError::NotFound)?.clone();
            if i.actor != Actor::Player(f.owner) {
                return Err(GameError::NotOwned.into());
            }
            if !matches!(f.leg, MissionLeg::Outbound | MissionLeg::Holding) {
                return Err(GameError::NotOutbound.into());
            }
            if i.at >= effective_fleet_due(&w, &f) {
                return Err(invariant("arrival not settled before recall"));
            }
            c.cancelled_events.push(ScheduledEvent::FleetLegDue {
                fleet: f.id,
                generation: f.generation,
                expected_leg: f.leg,
            });
            f.generation = f.generation.checked_add(1).ok_or(GameError::NumericRange)?;
            f.revision = f.revision.checked_add(1).ok_or(GameError::NumericRange)?;
            let return_duration = if f.leg == MissionLeg::Holding {
                f.terms.duration_ms
            } else {
                i.at - f.launched_at
            };
            f.leg = MissionLeg::Returning;
            f.return_reason = Some(MissionReturnReason::VoluntaryRecall);
            if return_duration == 0 {
                terminal_return(&mut c, s, &mut w, i, &mut f, r)?;
            } else {
                f.due_at = deadline(i.at, return_duration)?;
                schedule(&mut c, i, &f);
            }
            if format == TransitionFormat::LegacyRecallReports
                && (return_duration != 0 || is_probe_only_espionage(&f))
            {
                own_report(s, &mut w, i, &f, "Recalled");
            }
            c.affected_viewers.insert(f.owner);
            if let Some(owner) = f.authorization.target_owner {
                c.affected_viewers.insert(owner);
            }
            w.fleets.insert(*fleet, f);
            crate::attack_groups::recalled(i, *fleet, &mut c, &mut w)?;
        }
        Input::Event(ScheduledEvent::FleetLegDue {
            fleet,
            generation,
            expected_leg,
        }) => {
            let mut f = w
                .fleets
                .get(fleet)
                .ok_or_else(|| invariant("missing due fleet"))?
                .clone();
            if f.generation != *generation || f.leg != *expected_leg {
                return Ok(c);
            }
            if i.at != f.due_at {
                return Err(invariant("fleet deadline mismatch"));
            }
            f.generation = f.generation.checked_add(1).ok_or(GameError::NumericRange)?;
            f.revision = f.revision.checked_add(1).ok_or(GameError::NumericRange)?;
            c.affected_viewers.insert(f.owner);
            if f.leg == MissionLeg::Returning {
                terminal_return(&mut c, s, &mut w, i, &mut f, r)?;
            } else if f.leg == MissionLeg::Holding {
                f.leg = MissionLeg::Returning;
                f.return_reason = Some(MissionReturnReason::MissionComplete);
                f.due_at = deadline(i.at, f.terms.duration_ms)?;
                schedule(&mut c, i, &f);
                if let Some(host) = f.authorization.target_owner {
                    c.affected_viewers.insert(host);
                }
            } else if f.leg == MissionLeg::Outbound {
                let survey = crate::s001::survey_angle(&f.intent).is_some();
                let physical = if survey {
                    Ok((f.destination_coordinates, None))
                } else {
                    target(s, &f.intent.destination, r)
                };
                let invalid_target = matches!(physical, Err(Fault::Game(GameError::NotFound)));
                match physical {
                    Err(Fault::Game(GameError::NotFound)) => {
                        own_report(s, &mut w, i, &f, "MissionFailed")
                    }
                    Err(e) => return Err(e),
                    Ok((_, target_owner)) => {
                        match f.intent.mission {
                            Mission::Hold => crate::holding::arrive(s, i, &mut f, &mut c, &mut w)?,
                            Mission::Deploy => {
                                let MissionDestination::Body { id, .. } = f.intent.destination
                                else {
                                    return Err(invariant("deploy target"));
                                };
                                if target_owner != Some(f.owner) {
                                    return Err(invariant("deploy owner"));
                                }
                                let cargo = resources(
                                    f.cargo,
                                    Resources::from_values([
                                        0,
                                        0,
                                        (f.terms.fuel / SCALE / 2) * SCALE,
                                    ]),
                                    true,
                                )?;
                                credit(&mut c, s, id, cargo, i.at, r)?;
                                for ship in &f.ships {
                                    inventory(&mut c, s, id, f.owner, ship.ship_type, ship.count)?;
                                    let lots = take_asset_quantity(
                                        &mut w.lots,
                                        f.owner,
                                        item(ship.ship_type),
                                        &AssetLocation::Fleet(f.id),
                                        ship.count,
                                        Some(AssetLocation::Body(id)),
                                    )?;
                                    w.lots.extend(lots);
                                }
                                f.cargo = cargo;
                                own_report(s, &mut w, i, &f, "Deployed");
                                f.cargo = Resources::default();
                                f.leg = MissionLeg::Deployed;
                            }
                            Mission::Colonize => crate::colonization::colony_arrival(
                                s,
                                i,
                                &mut f,
                                r,
                                &mut c,
                                &mut w,
                                &mut audits,
                            )?,
                            Mission::Transport => {
                                let MissionDestination::Body { id, .. } = f.intent.destination
                                else {
                                    return Err(invariant("transport target"));
                                };
                                let cargo = f.cargo;
                                audits.push(json!({"kind":"TransportDeliveryEvidence","input":i.id,"at":i.at,"sequence":i.sequence,"sender":f.owner,"recipient":target_owner,"fleet":f.id,"origin":f.intent.origin,"target":id,"cargo":wire_resources(cargo),"sender_score_value_micro":value_completed_assets(&w.lots,f.owner)?.to_string(),"recipient_score_value_micro":value_completed_assets(&w.lots,expected_recipient(&f.intent.destination)?)?.to_string(),"policy_hash":r.hash}));
                                credit(&mut c, s, id, cargo, i.at, r)?;
                                let mut payloads = std::collections::BTreeMap::new();
                                for owner in [Some(f.owner), target_owner].into_iter().flatten() {
                                    let mut payload = json!({"kind":"Delivered","at":i.at,"sender":f.owner,"recipient":target_owner,"origin":f.origin_coordinates,"target":f.destination_coordinates,"cargo":wire_resources(cargo)});
                                    // Snapshot available names without making delivery depend on
                                    // the origin still existing. Coordinates always remain useful.
                                    for (key, body_id) in
                                        [("origin_name", f.intent.origin), ("target_name", id)]
                                    {
                                        if let Some(name) = s
                                            .bodies
                                            .get(&body_id)
                                            .and_then(|body| body.name.as_ref())
                                        {
                                            payload[key] = json!(name);
                                        }
                                    }
                                    let payload = with_moon_endpoints(s, &f, payload);
                                    payloads.insert(owner, payload);
                                }
                                mission_report(&mut w, i, &f, "Delivered", payloads);
                                f.cargo = Resources::default();
                            }
                            Mission::Harvest => {
                                let MissionDestination::Debris { field_identity, .. } =
                                    f.intent.destination
                                else {
                                    return Err(invariant("harvest target"));
                                };
                                let field = w
                                    .debris
                                    .get_mut(&field_identity)
                                    .ok_or_else(|| invariant("missing harvest field"))?;
                                let cap = committed_capacity(&f.ships, &f.terms, r)?;
                                let recycler = f
                                    .ships
                                    .iter()
                                    .find(|x| x.ship_type == ShipType::Recycler)
                                    .map_or(0, |x| x.count)
                                    .checked_mul(
                                        f.terms
                                            .cargo_profile
                                            .as_ref()
                                            .map_or(RECYCLER_HARVEST_CAPACITY / SCALE, |p| {
                                                p.harvest_per_recycler
                                            }),
                                    )
                                    .and_then(|n| n.checked_mul(SCALE))
                                    .ok_or(GameError::NumericRange)?;
                                let free = (cap - sum(f.cargo)?).max(0).min(recycler) / SCALE;
                                let [m, k, d] = harvest_allocation(
                                    [
                                        field.metal / SCALE,
                                        field.crystal / SCALE,
                                        field.deuterium / SCALE,
                                    ],
                                    free,
                                )?;
                                field.metal -= m * SCALE;
                                field.crystal -= k * SCALE;
                                field.deuterium -= d * SCALE;
                                field.revision = field
                                    .revision
                                    .checked_add(1)
                                    .ok_or(GameError::NumericRange)?;
                                let harvested =
                                    Resources::from_values([m * SCALE, k * SCALE, d * SCALE]);
                                f.cargo = resources(f.cargo, harvested, true)?;
                                let mut payload = own_report_payload(s, i, &f, "Harvested");
                                // Capture the collection at arrival: total cargo also includes
                                // resources loaded at launch and cannot stand in for this fact.
                                payload["harvested"] = wire_resources(harvested);
                                mission_report(
                                    &mut w,
                                    i,
                                    &f,
                                    "Harvested",
                                    std::collections::BTreeMap::from([(f.owner, payload)]),
                                );
                            }
                            Mission::Attack
                                if matches!(
                                    f.intent.destination,
                                    MissionDestination::Site { .. }
                                ) =>
                            {
                                crate::site_encounter::arrive(s, i, &mut f, r, &mut w)?
                            }
                            Mission::Attack | Mission::DestroyMoon => {
                                crate::encounter::attack_encounter(
                                    s,
                                    i,
                                    &mut f,
                                    r,
                                    &mut c,
                                    &mut w,
                                    &mut audits,
                                )?
                            }
                            Mission::Espionage if survey => {}
                            Mission::Espionage => crate::encounter::spy_encounter(
                                s,
                                i,
                                &mut f,
                                r,
                                &mut c,
                                &mut w,
                                &mut audits,
                            )?,
                        }
                        if let MissionDestination::Body { id, .. } = f.intent.destination
                            && !w.destroyed_moons.contains_key(&id)
                        {
                            signal(&mut w, id, i, ActivityCause::Contact);
                            if let Some(owner) = target_owner {
                                c.affected_viewers.insert(owner);
                            }
                        }
                    }
                }
                if matches!(
                    f.leg,
                    MissionLeg::Colonized | MissionLeg::Deployed | MissionLeg::Holding
                ) {
                    // The single consumed ship leaves no empty return obligation.
                } else if f.ships.is_empty() {
                    crate::site_encounter::settle_reference(&mut w, i, &f)?;
                    f.leg = MissionLeg::Destroyed;
                } else {
                    f.leg = MissionLeg::Returning;
                    f.return_reason = Some(if invalid_target {
                        MissionReturnReason::InvalidTarget
                    } else {
                        MissionReturnReason::MissionComplete
                    });
                    f.due_at = deadline(i.at, f.terms.duration_ms)?;
                    schedule(&mut c, i, &f);
                }
            } else {
                return Err(invariant("terminal fleet scheduled"));
            }
            w.fleets.insert(*fleet, f);
        }
        Input::Event(ScheduledEvent::DebrisCleanupDue { field, generation }) => {
            let f = w
                .debris
                .get_mut(field)
                .ok_or_else(|| invariant("missing cleanup field"))?;
            if f.generation != *generation || !f.marker_present {
                return Ok(c);
            }
            if f.cleanup_at != i.at {
                return Err(invariant("cleanup deadline mismatch"));
            }
            if f.total() < 300 * i128::from(SCALE)
                && debris_reference_count(*field, w.fleets.values()) == 0
            {
                audits.push(json!({"kind":"DebrisCleanupLoss","field":f.id,"metal":f.metal.to_string(),"crystal":f.crystal.to_string(),"deuterium":f.deuterium.to_string()}));
                f.metal = 0;
                f.crystal = 0;
                f.deuterium = 0;
                f.marker_present = false;
            } else {
                f.cleanup_at = next_debris_cleanup(i.at)?;
                c.events.push(NewEvent {
                    id: InputId(derived_id(i.id, "cleanup:0")),
                    at: f.cleanup_at,
                    event: ScheduledEvent::DebrisCleanupDue {
                        field: *field,
                        generation: *generation,
                    },
                });
            }
            f.revision = f.revision.checked_add(1).ok_or(GameError::NumericRange)?;
        }
        Input::Command(Command::World {
            action:
                action @ (WorldAction::MarkReportRead { .. }
                | WorldAction::MarkReportsRead { .. }
                | WorldAction::ArchiveReport { .. }
                | WorldAction::SetReportHidden { .. }
                | WorldAction::SetReportsHidden { .. }
                | WorldAction::SetReportStarred { .. }),
        }) => {
            let Actor::Player(owner) = i.actor else {
                return Err(invariant("report actor"));
            };
            let reports = action.report_ids();
            if reports.is_empty() {
                return Err(GameError::InvalidInput.into());
            }
            // Validate the entire batch before changing any recipient preference.
            for report in &reports {
                if !w
                    .reports
                    .get(report)
                    .is_some_and(|r| r.payloads.contains_key(&owner))
                {
                    return Err(GameError::NotFound.into());
                }
                if matches!(
                    action,
                    WorldAction::SetReportHidden { hidden: true, .. }
                        | WorldAction::SetReportsHidden { hidden: true, .. }
                ) && w.report_states.iter().any(|state| {
                    state.report == *report && state.recipient == owner && state.starred
                }) {
                    return Err(GameError::InvalidInput.into());
                }
            }
            for report in reports {
                let idx = if let Some(idx) = w
                    .report_states
                    .iter()
                    .position(|x| x.report == report && x.recipient == owner)
                {
                    idx
                } else {
                    w.report_states.push(RecipientReportState {
                        report,
                        recipient: owner,
                        read: false,
                        hidden: false,
                        starred: false,
                        shared: false,
                    });
                    w.report_states.len() - 1
                };
                match action {
                    WorldAction::ArchiveReport { .. } => w.report_states[idx].hidden = true,
                    WorldAction::SetReportHidden { hidden, .. }
                    | WorldAction::SetReportsHidden { hidden, .. } => {
                        w.report_states[idx].hidden = *hidden
                    }
                    WorldAction::SetReportStarred { starred, .. } => {
                        w.report_states[idx].starred = *starred
                    }
                    _ => w.report_states[idx].read = true,
                }
            }
            c.affected_viewers.insert(owner);
        }
        _ => {
            c = crate::progression::resolve(s, i, r)?;
            progression_valuation(s, r, &c, &mut w, historical_prices.then_some(i))?;
        }
    }
    combine_asset_quantities(&mut w.lots)?;
    validate_committed_value_capacity(s, &c, &w, (!historical_prices).then_some(r))?;
    let mut values = std::collections::BTreeMap::<(PlayerId, Option<OperationId>), i128>::new();
    for lot in &facts.records.lots {
        *values
            .entry((lot.owner, lot.acquisition.as_ref().map(|a| a.id)))
            .or_default() -= i128::from(lot.quantity) * i128::from(lot.unit_value_micro);
    }
    for lot in &w.lots {
        *values
            .entry((lot.owner, lot.acquisition.as_ref().map(|a| a.id)))
            .or_default() += i128::from(lot.quantity) * i128::from(lot.unit_value_micro);
    }
    let mut deltas = vec![];
    for ((player, lot), delta) in values {
        if delta != 0 {
            deltas.push(ScoreLedgerDelta {
                lot,
                input: i.id,
                player,
                delta: i64::try_from(delta).map_err(|_| invariant("score delta overflow"))?,
                valuation_hash: r.hash.clone(),
            });
        }
    }
    for owner in &facts.covered_players {
        value_completed_assets(&w.lots, *owner)?;
    }
    c.world = Some(WorldChanges {
        records: w,
        score_deltas: deltas,
        audits,
    });
    Ok(c)
}
/// Base debris collection limit per Recycler, in resource micro-units.
pub const RECYCLER_HARVEST_CAPACITY: i64 = 20_000 * SCALE;

pub fn cargo_percent_per_level(r: &Ruleset) -> Option<u8> {
    r.artifact
        .world
        .as_ref()?
        .hyperspace_cargo_percent_per_level
}

pub fn cargo_bonus_percent(r: &Ruleset, level: u32) -> i64 {
    i64::from(cargo_percent_per_level(r).unwrap_or(0)) * i64::from(level)
}

/// Apply the total bonus once to each hull, rounding down to whole units.
pub fn boosted_capacity(base: i64, bonus_percent: i64) -> Result<i64, GameError> {
    let units = i128::from(base) * (100 + i128::from(bonus_percent)) / 100;
    i64::try_from(units).map_err(|_| GameError::NumericRange)
}

pub fn payload_capacity(ships: &[ShipStack], r: &Ruleset) -> Result<i64, GameError> {
    capacity_of(ships, |ship| base_capacity(ship, r))
}

pub fn researched_payload_capacity(
    ships: &[ShipStack],
    r: &Ruleset,
    level: u32,
) -> Result<i64, GameError> {
    let bonus = cargo_bonus_percent(r, level);
    capacity_of(ships, |ship| {
        boosted_capacity(base_capacity(ship, r)?, bonus)
    })
}

fn base_capacity(ship: ShipType, r: &Ruleset) -> Result<i64, GameError> {
    r.artifact
        .ships
        .get(&ship)
        .map(|rule| rule.capacity)
        .ok_or(GameError::UnavailableContent)
}

pub fn committed_capacity(
    ships: &[ShipStack],
    terms: &FleetTerms,
    r: &Ruleset,
) -> Result<i64, GameError> {
    match &terms.cargo_profile {
        Some(profile) => capacity_of(ships, |ship| {
            profile
                .per_ship
                .get(&ship)
                .copied()
                .ok_or(GameError::InvalidInput)
        }),
        None => payload_capacity(ships, r),
    }
}

fn capacity_of(
    ships: &[ShipStack],
    per_ship: impl Fn(ShipType) -> Result<i64, GameError>,
) -> Result<i64, GameError> {
    ships.iter().try_fold(0i64, |sum, x| {
        let units = per_ship(x.ship_type)?;
        sum.checked_add(
            x.count
                .checked_mul(units)
                .and_then(|n| n.checked_mul(SCALE))
                .ok_or(GameError::NumericRange)?,
        )
        .ok_or(GameError::NumericRange)
    })
}

fn expected_recipient(d: &MissionDestination) -> Result<PlayerId, Fault> {
    if let MissionDestination::Body { expected_owner, .. } = d {
        Ok(*expected_owner)
    } else {
        Err(invariant("missing delivery recipient"))
    }
}
