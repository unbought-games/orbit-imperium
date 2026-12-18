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

pub const LAST_DOCK: i64 = 1_798_988_400_000;
pub const SHIFT: i64 = 21_600_000;
pub const BATTERY: i64 = 20;
pub fn civilian(u: UniverseId, e: Epoch) -> PlayerId {
    PlayerId(derived_id(InputId(e.0), &format!("s001:keel:{u}")))
}
pub fn shift(at: i64) -> Option<i64> {
    (at <= LAST_DOCK).then(|| (at + SHIFT / 2 + SHIFT - 1) / SHIFT * SHIFT)
}
pub fn whole(r: Resources) -> Resources {
    Resources::from_values(r.values().map(|v| v / SCALE))
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Yard {
    pub planet: BodyId,
    pub open: bool,
    pub ark: Resources,
    pub defenses: Resources,
    pub funded: Option<Resources>,
    pub excluded: Vec<PlayerId>,
}
pub(crate) fn validate_transport(
    w: &WorldFacts,
    owner: PlayerId,
    intent: &FleetIntent,
    at: i64,
) -> Result<(), GameError> {
    if let Some(y) = &w.keel
        && matches!(intent.destination,MissionDestination::Body{id,..} if id==y.planet)
        && intent.mission == Mission::Transport
    {
        if !y.open || at > LAST_DOCK || y.excluded.contains(&owner) {
            return Err(GameError::UnavailableContent);
        }
    } else if intent.keel_defenses {
        return Err(GameError::InvalidInput);
    }
    Ok(())
}
pub(crate) fn validate_batch(
    w: &WorldFacts,
    i: &OrderedInput,
    r: &Ruleset,
    s: &GameState,
) -> Result<(), GameError> {
    if let Input::Command(Command::StartManufacture {
        body,
        item,
        quantity,
        ..
    }) = i.payload
        && i.actor == Actor::Player(civilian(i.universe, i.epoch))
    {
        let y = w.keel.as_ref().ok_or(GameError::UnavailableContent)?;
        if body != y.planet
            || item != ManufacturedItem::Defense(DefenseId::RocketLauncher)
            || quantity != BATTERY
            || y.funded
                != Some(whole(
                    manufacture_terms(
                        s.bodies.get(&body).ok_or(GameError::NotFound)?,
                        item,
                        quantity,
                        r,
                    )?
                    .paid(),
                ))
        {
            return Err(GameError::InsufficientResources);
        }
    }
    Ok(())
}
pub(crate) fn unload(
    w: &WorldFacts,
    f: &MissionFleet,
    id: BodyId,
    at: i64,
) -> (Resources, Option<serde_json::Value>) {
    let Some(y) = w.keel.as_ref().filter(|k| k.planet == id) else {
        return (f.cargo, None);
    };
    let defense = f.intent.keel_defenses;
    let mut left = whole(f.cargo).values();
    let mut accepted = if defense { y.defenses } else { y.ark }.values();
    for (n, remaining) in accepted.iter_mut().zip(&mut left) {
        *n = if at > LAST_DOCK {
            0
        } else {
            (*n).min(*remaining)
        };
        *remaining -= *n;
    }
    let safe = (!defense && accepted != [0; 3])
        .then(|| shift(at))
        .flatten();
    (
        Resources::from_values(accepted.map(|n| n * SCALE)),
        Some(serde_json::json!({
            "purpose":if defense{"defenses"}else{"ark"},"accepted":Resources::from_values(accepted),
            "returned":Resources::from_values(left),"shift":safe
        })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keel_shifts_include_three_hours_exactly_and_never_accept_post_cutoff() {
        let jan3 = LAST_DOCK - 15 * 3_600_000;
        assert_eq!(shift(jan3 + 15 * 3_600_000), Some(jan3 + 18 * 3_600_000));
        assert_eq!(shift(jan3 + 15 * 3_600_000 + 1), None);
        assert_eq!(shift(jan3 - 9 * 3_600_000 + 60_000), Some(jan3));
        assert_eq!(shift(jan3 - 9 * 3_600_000), Some(jan3 - SHIFT));
    }
}
