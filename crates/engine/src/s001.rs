//! Opening-only facts supplied by the installed season. All other worlds omit them.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SalvageSky {
    pub stations: BTreeSet<BodyId>,
    /// Positions 1/2 and 3/4 alternate as linked observation angles.
    pub first_angle: u32,
}

pub fn survey_angle(intent: &FleetIntent) -> Option<u32> {
    if let MissionDestination::EmptyPosition {
        coordinates:
            Coordinates {
                galaxy: 1,
                system: 101,
                position,
            },
        slot_revision: 0,
    } = intent.destination
        && intent.mission == Mission::Espionage
        && (1..=4).contains(&position)
        && matches!(intent.ships.as_slice(),[s] if s.ship_type==ShipType::EspionageProbe && s.count==1)
        && intent.cargo == Resources::default()
        && intent.cargo_fill.is_none()
    {
        Some(position)
    } else {
        None
    }
}
pub(crate) fn target_eligibility(
    s: &GameState,
    actor: PlayerId,
    body: Option<BodyId>,
    owner: Option<PlayerId>,
    mission: Mission,
    at: Timestamp,
    r: &Ruleset,
) -> Result<(), GameError> {
    let result = check_mission_eligibility(s, actor, owner, mission, at, r);
    if result == Err(GameError::BeginnerProtected)
        && matches!(mission, Mission::Espionage | Mission::Attack)
        && body.is_some_and(|id| {
            s.world
                .as_ref()
                .and_then(|w| w.salvage.as_ref())
                .is_some_and(|sky| sky.stations.contains(&id))
        })
    {
        return Ok(());
    }
    result
}
