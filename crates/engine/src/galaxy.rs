use crate::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GalaxyPosition {
    pub coordinates: Coordinates,
    pub body: Option<PublicBody>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moon: Option<PublicMoon>,
    pub debris: Option<PublicDebris>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abandoned_until: Option<Timestamp>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublicMoon {
    pub id: BodyId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub activity: PublicActivity,
    pub diameter_km: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarWindow {
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PublicBody {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub war_with_viewer: Option<WarWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub id: BodyId,
    pub kind: BodyKind,
    pub owner: PlayerId,
    pub activity: PublicActivity,
    pub inactivity: Inactivity,
    pub vacation: bool,
    pub espionage_eligible: bool,
    #[serde(default)]
    pub attack_blocker: Option<GameError>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicDebris {
    pub field_identity: OperationId,
    pub metal: String,
    pub crystal: String,
    pub deuterium: String,
}
impl PublicDebris {
    pub fn from_field(f: &DebrisField) -> Option<Self> {
        (f.marker_present && f.total() >= 300 * i128::from(SCALE)).then(|| Self {
            field_identity: f.id,
            metal: (f.metal / SCALE).to_string(),
            crystal: (f.crystal / SCALE).to_string(),
            deuterium: (f.deuterium / SCALE).to_string(),
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GalaxySystem {
    pub galaxy: u32,
    pub system: u32,
    pub positions: Vec<GalaxyPosition>,
    pub observed_at: Timestamp,
}
impl DestinationSelection {
    pub fn coordinates(&self) -> Coordinates {
        match self {
            Self::BodyAt { coordinates, .. }
            | Self::EmptyPositionAt { coordinates }
            | Self::DebrisAt { coordinates } => *coordinates,
        }
    }
}

/// The public identity visible at one requested coordinate in a single snapshot.
pub enum DestinationFacts {
    Body(BodyKind, Option<(BodyId, PlayerId)>),
    PlanetSlot(Option<PlanetSlot>),
    Debris(Option<OperationId>),
}

impl DestinationFacts {
    pub fn resolve(
        self,
        coordinates: Coordinates,
        r: &Ruleset,
    ) -> Result<MissionDestination, GameError> {
        if !r
            .artifact
            .universe
            .as_ref()
            .is_some_and(|u| u.contains(coordinates))
        {
            return Err(GameError::NotFound);
        }
        match self {
            Self::Body(expected_kind, body) => {
                let (id, expected_owner) = body.ok_or(GameError::NotFound)?;
                Ok(MissionDestination::Body {
                    id,
                    expected_kind,
                    expected_owner,
                })
            }
            Self::Debris(field) => Ok(MissionDestination::Debris {
                coordinates,
                field_identity: field.ok_or(GameError::NoHarvestTarget)?,
            }),
            Self::PlanetSlot(slot) => {
                if !r.colonization() {
                    return Err(GameError::UnavailableContent);
                }
                let slot = slot.ok_or(GameError::PolicyUnavailable)?;
                if slot.occupant.is_some() {
                    return Err(GameError::PositionOccupied);
                }
                Ok(MissionDestination::EmptyPosition {
                    coordinates,
                    slot_revision: slot.revision,
                })
            }
        }
    }
}

pub fn resolve_destination(
    s: &GameState,
    selection: DestinationSelection,
    r: &Ruleset,
) -> Result<MissionDestination, GameError> {
    let coords = selection.coordinates();
    if !r
        .artifact
        .universe
        .as_ref()
        .is_some_and(|u| u.contains(coords))
    {
        return Err(GameError::NotFound);
    }
    let w = world_facts(s).map_err(|_| GameError::InvalidInput)?;
    if !w
        .covered_coordinates
        .contains(&(coords.galaxy, coords.system, coords.position))
    {
        return Err(GameError::InvalidInput);
    }
    let facts = match selection {
        DestinationSelection::EmptyPositionAt { .. } => {
            DestinationFacts::PlanetSlot(planet_slot(s, coords).ok().cloned())
        }
        DestinationSelection::BodyAt { kind, .. } => DestinationFacts::Body(
            kind,
            s.bodies
                .values()
                .find(|b| b.coordinates == coords && b.kind == kind)
                .map(|b| (b.id, b.owner)),
        ),
        DestinationSelection::DebrisAt { .. } => DestinationFacts::Debris(
            w.records
                .debris
                .values()
                .find(|f| f.coordinates == coords && f.marker_present)
                .map(|f| f.id),
        ),
    };
    facts.resolve(coords, r)
}
pub fn galaxy_system(
    s: &GameState,
    viewer: PlayerId,
    galaxy: u32,
    system: u32,
    at: Timestamp,
    r: &Ruleset,
) -> Result<GalaxySystem, GameError> {
    let dimensions = r
        .artifact
        .universe
        .as_ref()
        .ok_or(GameError::UnavailableContent)?;
    if !dimensions.contains(Coordinates {
        galaxy,
        system,
        position: 1,
    }) {
        return Err(GameError::NotFound);
    }
    let w = world_facts(s).map_err(|_| GameError::InvalidInput)?;
    let mut positions = vec![];
    for position in 1..=dimensions.positions_per_system {
        let coordinates = Coordinates {
            galaxy,
            system,
            position,
        };
        if !w.covered_coordinates.contains(&(galaxy, system, position)) {
            return Err(GameError::InvalidInput);
        }
        let body = if let Some(b) = s
            .bodies
            .values()
            .find(|b| b.coordinates == coordinates && b.kind == BodyKind::Planet)
        {
            let p = w
                .records
                .policies
                .get(&b.owner)
                .ok_or(GameError::InvalidInput)?;
            Some(PublicBody {
                war_with_viewer: w.records.war_with_viewer(viewer, b.owner, at).map(|war| {
                    WarWindow {
                        starts_at: war.starts_at,
                        ends_at: war.ends_at,
                    }
                }),
                id: b.id,
                kind: b.kind,
                name: b.name.clone(),
                owner: b.owner,
                activity: public_activity(
                    w.records.activity.get(&b.id).map(|a| a.last_signal_at),
                    at,
                )
                .map_err(|_| GameError::InvalidInput)?,
                inactivity: inactivity(p.last_presence_at, at)
                    .map_err(|_| GameError::InvalidInput)?,
                vacation: p.vacation.is_active(),
                attack_blocker: check_mission_eligibility(
                    s,
                    viewer,
                    Some(b.owner),
                    Mission::Attack,
                    at,
                    r,
                )
                .err(),
                espionage_eligible: b.owner != viewer
                    && check_mission_eligibility(
                        s,
                        viewer,
                        Some(b.owner),
                        Mission::Espionage,
                        at,
                        r,
                    )
                    .is_ok(),
            })
        } else {
            None
        };
        let debris = w
            .records
            .debris
            .values()
            .filter(|f| f.coordinates == coordinates)
            .find_map(PublicDebris::from_field);
        let moon = body
            .as_ref()
            .and_then(|parent| {
                w.records
                    .moons
                    .values()
                    .find(|m| m.parent == parent.id && s.bodies.contains_key(&m.body))
                    .map(|m| {
                        Ok(PublicMoon {
                            id: m.body,
                            diameter_km: m.diameter_km,
                            name: s.bodies[&m.body].name.clone(),
                            activity: public_activity(
                                w.records.activity.get(&m.body).map(|a| a.last_signal_at),
                                at,
                            )
                            .map_err(|_| GameError::PolicyUnavailable)?,
                        })
                    })
            })
            .transpose()?;
        positions.push(GalaxyPosition {
            moon,
            coordinates,
            body,
            debris,
            abandoned_until: w
                .records
                .abandonments
                .values()
                .find(|t| t.coordinates == coordinates && !t.released)
                .map(|t| t.release_at),
        });
    }
    Ok(GalaxySystem {
        galaxy,
        system,
        positions,
        observed_at: at,
    })
}
