use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", content = "key")]
pub enum ScopeKey {
    Site(SiteId),
    Player(PlayerId),
    Location(Coordinates),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OrderKey {
    pub at_ms: i64,
    pub phase: u8,
    #[serde(with = "crate::decimal_wire")]
    pub ordinal: i64,
}

#[derive(Clone, Debug, Default)]
pub struct ScopeReferences {
    pub sites: BTreeMap<SiteId, Coordinates>,
    pub fleet_sites: BTreeMap<FleetId, SiteId>,
    pub empire: BTreeSet<ScopeKey>,
    pub attack_groups: BTreeSet<ScopeKey>,
    pub holding: BTreeSet<ScopeKey>,
    pub moon_removal: BTreeSet<ScopeKey>,
    pub missiles: BTreeMap<OperationId, (PlayerId, PlayerId, Coordinates, Coordinates)>,
    pub bodies: BTreeMap<BodyId, (PlayerId, Coordinates)>,
    pub fleets: BTreeMap<FleetId, (PlayerId, Option<PlayerId>, Coordinates, Coordinates)>,
    pub operations: BTreeMap<OperationId, PlayerId>,
    pub debris: BTreeMap<OperationId, Coordinates>,
    pub parents: BTreeMap<CommandId, BTreeSet<ScopeKey>>,
}
fn fleet_scopes(fleet: FleetId, refs: &ScopeReferences) -> Option<BTreeSet<ScopeKey>> {
    let (owner, target, origin, destination) = refs.fleets.get(&fleet)?;
    let mut scopes = BTreeSet::from([
        ScopeKey::Player(*owner),
        ScopeKey::Location(*origin),
        ScopeKey::Location(*destination),
    ]);
    scopes.extend(target.map(ScopeKey::Player));
    scopes.extend(refs.fleet_sites.get(&fleet).copied().map(ScopeKey::Site));
    Some(scopes)
}
fn location(body: BodyId, refs: &ScopeReferences, scopes: &mut BTreeSet<ScopeKey>) {
    if let Some((_, coords)) = refs.bodies.get(&body) {
        scopes.insert(ScopeKey::Location(*coords));
    }
}
pub fn command_scopes(
    actor: PlayerId,
    command: &Command,
    refs: &ScopeReferences,
) -> Result<BTreeSet<ScopeKey>, GameError> {
    let mut scopes = BTreeSet::from([ScopeKey::Player(actor)]);
    scopes.extend(refs.holding.iter().cloned());
    scopes.extend(refs.moon_removal.iter().cloned());
    scopes.extend(refs.empire.iter().cloned());
    scopes.extend(refs.attack_groups.iter().cloned());
    match command {
        Command::World {
            action: WorldAction::JumpShips { intent, .. },
        } => {
            location(intent.source, refs, &mut scopes);
            location(intent.destination, refs, &mut scopes);
        }
        Command::World {
            action:
                WorldAction::ScanPlanet {
                    source_moon,
                    target_planet,
                },
        } => {
            location(*source_moon, refs, &mut scopes);
            location(*target_planet, refs, &mut scopes);
            if let Some((owner, _)) = refs.bodies.get(target_planet) {
                scopes.insert(ScopeKey::Player(*owner));
            }
        }
        Command::World {
            action: WorldAction::CreateAttackGroup { fleet },
        } => {
            scopes.extend(fleet_scopes(*fleet, refs).unwrap_or_default());
        }
        Command::World {
            action:
                WorldAction::InviteAttackGroup { player, .. }
                | WorldAction::RevokeAttackGroupInvitation { player, .. },
        } => {
            scopes.insert(ScopeKey::Player(*player));
        }
        Command::World {
            action: WorldAction::SupplyHoldingFleet { intent, .. },
        } => {
            location(intent.source_planet, refs, &mut scopes);
            scopes.extend(fleet_scopes(intent.fleet, refs).unwrap_or_default());
        }
        Command::World {
            action: WorldAction::AbandonPlanet { body, .. },
        } => location(*body, refs, &mut scopes),
        Command::World {
            action: WorldAction::LaunchMissiles { intent, .. },
        } => {
            location(intent.origin, refs, &mut scopes);
            location(intent.target.id, refs, &mut scopes);
            scopes.insert(ScopeKey::Player(intent.target.expected_owner));
        }
        Command::World {
            action: WorldAction::LaunchFleet { intent, .. },
        } => {
            location(intent.origin, refs, &mut scopes);
            match &intent.destination {
                MissionDestination::Site { selection } => {
                    scopes.insert(ScopeKey::Site(selection.id));
                    scopes.extend(
                        refs.sites
                            .get(&selection.id)
                            .copied()
                            .map(ScopeKey::Location),
                    );
                }
                MissionDestination::Body {
                    id, expected_owner, ..
                } => {
                    scopes.insert(ScopeKey::Player(*expected_owner));
                    location(*id, refs, &mut scopes);
                }
                MissionDestination::Debris { coordinates, .. }
                | MissionDestination::EmptyPosition { coordinates, .. } => {
                    scopes.insert(ScopeKey::Location(*coordinates));
                }
            }
        }
        Command::LaunchTransport { origin, target, .. } => {
            location(*origin, refs, &mut scopes);
            location(*target, refs, &mut scopes);
            if let Some((owner, _)) = refs.bodies.get(target) {
                scopes.insert(ScopeKey::Player(*owner));
            }
        }
        Command::World {
            action: WorldAction::RecallMission { fleet },
        }
        | Command::RecallFleet { fleet } => {
            scopes.extend(fleet_scopes(*fleet, refs).unwrap_or_default());
            if let Some(parent) = refs.parents.get(&CommandId(fleet.0)) {
                scopes.extend(parent.iter().cloned());
            }
        }
        Command::CancelConstruction { operation }
        | Command::CancelResearch { operation }
        | Command::TrimDevelopmentQueue { operation, .. } => {
            scopes.extend(
                refs.operations
                    .get(operation)
                    .copied()
                    .map(ScopeKey::Player),
            );
            if let Some(parent) = refs.parents.get(&CommandId(operation.0)) {
                scopes.extend(parent.iter().cloned());
            }
        }
        _ => {}
    }
    Ok(scopes)
}
pub fn event_scopes(
    event: &ScheduledEvent,
    refs: &ScopeReferences,
) -> Result<BTreeSet<ScopeKey>, InvariantError> {
    let scopes = match event {
        ScheduledEvent::EmpireDeletionDue { player } => {
            Some(BTreeSet::from([ScopeKey::Player(*player)]))
        }
        ScheduledEvent::AttackGroupDue { .. } => Some(refs.attack_groups.clone()),
        ScheduledEvent::AbandonedSlotDue {
            coordinates, owner, ..
        } => Some(BTreeSet::from([
            ScopeKey::Player(*owner),
            ScopeKey::Location(*coordinates),
        ])),
        ScheduledEvent::MissileImpact { flight, .. } => {
            refs.missiles.get(flight).map(|(a, b, c, d)| {
                BTreeSet::from([
                    ScopeKey::Player(*a),
                    ScopeKey::Player(*b),
                    ScopeKey::Location(*c),
                    ScopeKey::Location(*d),
                ])
            })
        }
        ScheduledEvent::FleetLegDue { fleet, .. }
        | ScheduledEvent::TransportArrived { fleet, .. }
        | ScheduledEvent::FleetReturned { fleet, .. } => fleet_scopes(*fleet, refs),
        ScheduledEvent::ConstructionDue { operation, .. }
        | ScheduledEvent::ResearchDue { operation, .. }
        | ScheduledEvent::ManufacturingDue { operation, .. } => refs
            .operations
            .get(operation)
            .map(|owner| BTreeSet::from([ScopeKey::Player(*owner)])),
        ScheduledEvent::DebrisCleanupDue { field, .. } => refs
            .debris
            .get(field)
            .map(|coords| BTreeSet::from([ScopeKey::Location(*coords)])),
    };
    let mut scopes =
        scopes.ok_or_else(|| InvariantError("missing immutable scheduling reference".into()))?;
    scopes.extend(refs.holding.iter().cloned());
    scopes.extend(refs.moon_removal.iter().cloned());
    scopes.extend(refs.empire.iter().cloned());
    scopes.extend(refs.attack_groups.iter().cloned());
    Ok(scopes)
}
pub fn validate_successor_scopes(
    parent: &BTreeSet<ScopeKey>,
    successors: &BTreeSet<ScopeKey>,
) -> Result<(), InvariantError> {
    if successors.is_empty() || !successors.is_subset(parent) {
        return Err(InvariantError("successor escapes its causal scopes".into()));
    }
    Ok(())
}
