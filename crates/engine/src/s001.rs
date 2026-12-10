//! Opening-only facts supplied by the installed season. All other worlds omit them.
use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SalvageSky {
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
