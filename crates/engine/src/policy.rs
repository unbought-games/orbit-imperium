//! G10 exact completed-value protection and separate human/contact activity.
use crate::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Inactivity {
    Active,
    Inactive7,
    Inactive28,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "minutes")]
pub enum PublicActivity {
    Recent,
    Minutes(u32),
    None,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerLifecycle {
    Active,
    DeletionPending,
    DeletionDraining,
    Removed,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerPolicy {
    /// Exclusive deadline in Unix milliseconds. Only restricts this actor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gameplay_ban_until: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gameplay_ban_reason: Option<Box<str>>,
    /// Explicit player intent. Automatic pending deletion is derived from presence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deletion_requested_at: Option<Timestamp>,
    pub player: PlayerId,
    pub last_presence_at: Timestamp,
    pub vacation: VacationState,
    pub lifecycle: PlayerLifecycle,
    pub policy_hash: Hash,
    pub revision: i64,
}
impl PlayerPolicy {
    pub fn require_gameplay(&self, at: Timestamp) -> Result<(), GameError> {
        if self.gameplay_ban_until.is_some_and(|until| at < until) {
            Err(GameError::ActorBanned)
        } else {
            Ok(())
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyActivity {
    pub body: BodyId,
    pub last_signal_at: Timestamp,
    pub cause: ActivityCause,
    pub input: InputId,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActivityCause {
    Foreground,
    Vacation,
    Launch,
    Contact,
    Return,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PresenceCause {
    Login,
    BodyVisit,
    GameplayGesture,
    Logout,
    AccountVisit,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresenceLink {
    pub presence: InputId,
    pub gameplay: InputId,
    pub player: PlayerId,
    pub body: Option<BodyId>,
    pub at: Timestamp,
}
fn age(before: Timestamp, at: Timestamp) -> Result<i64, InvariantError> {
    if before < 0 || at > MAX_WIRE_MS {
        return Err(InvariantError("invalid policy timestamp".into()));
    }
    at.checked_sub(before)
        .filter(|n| *n >= 0)
        .ok_or_else(|| InvariantError("future policy timestamp".into()))
}
pub fn inactivity(last: Timestamp, at: Timestamp) -> Result<Inactivity, InvariantError> {
    Ok(match age(last, at)? {
        0..604_800_000 => Inactivity::Active,
        604_800_000..2_419_200_000 => Inactivity::Inactive7,
        _ => Inactivity::Inactive28,
    })
}
pub fn public_activity(
    last: Option<Timestamp>,
    at: Timestamp,
) -> Result<PublicActivity, InvariantError> {
    Ok(match last.map(|last| age(last, at)).transpose()? {
        Some(0..900_000) => PublicActivity::Recent,
        Some(n @ 900_000..3_600_000) => PublicActivity::Minutes((n / 60_000) as u32),
        _ => PublicActivity::None,
    })
}
pub fn beginner_protected(
    a: i64,
    b: i64,
    a_inactive: bool,
    b_inactive: bool,
    multiplier: u32,
) -> Result<bool, InvariantError> {
    if multiplier == 0 {
        return Err(InvariantError("zero beginner protection multiplier".into()));
    }
    if a < 0 || b < 0 {
        return Err(InvariantError("negative completed asset valuation".into()));
    }
    let (low, high, inactive) = if a <= b {
        (a, b, a_inactive)
    } else {
        (b, a, b_inactive)
    };
    Ok(low < 5_000_000_000_000
        && i128::from(high) > i128::from(multiplier) * i128::from(low)
        && !inactive)
}
/// The season recruiter is created only by the epoch-gated Vigil transaction.
/// Public faction targets accept hostile visits from small empires. Outbound
/// faction orders still respect the defender's ordinary beginner protection.
pub fn vigil_recruiter(universe: UniverseId, epoch: Epoch) -> PlayerId {
    PlayerId(derived_id(
        InputId(epoch.0),
        &format!("s001:vigil-recruiter:{universe}"),
    ))
}

pub fn check_mission_eligibility(
    s: &GameState,
    actor: PlayerId,
    target: Option<PlayerId>,
    mission: Mission,
    at: Timestamp,
    r: &Ruleset,
) -> Result<(), GameError> {
    if !r.world()
        || !(matches!(
            mission,
            Mission::Transport | Mission::Harvest | Mission::Espionage
        ) || (mission == Mission::Hold && holding_enabled(r))
            || (mission == Mission::Attack && r.attacks())
            || (mission == Mission::DestroyMoon && moon_destruction_enabled(r))
            || (matches!(mission, Mission::Colonize | Mission::Deploy) && r.colonization()))
    {
        return Err(GameError::UnavailableContent);
    }
    if mission == Mission::Hold {
        can_hold(s, actor, target.ok_or(GameError::InvalidInput)?)?;
    }
    check_action_policy(s, actor, target, Some(mission), at, r, false)
}
/// Missile hostility uses the same player protections independently of fleet slots and missions.
pub fn check_missile_eligibility(
    s: &GameState,
    actor: PlayerId,
    target: PlayerId,
    at: Timestamp,
    r: &Ruleset,
) -> Result<(), GameError> {
    if missile_rules(r).is_none() {
        return Err(GameError::UnavailableContent);
    }
    check_action_policy(s, actor, Some(target), None, at, r, false)
}
/// NPC sites are authorized separately by stable identity, never by a fake player.
pub fn check_site_attack_eligibility(
    s: &GameState,
    actor: PlayerId,
    at: Timestamp,
    r: &Ruleset,
) -> Result<(), GameError> {
    if !r.attacks() {
        return Err(GameError::UnavailableContent);
    }
    check_action_policy(s, actor, None, Some(Mission::Attack), at, r, true)
}
pub(crate) fn check_survey_eligibility(
    s: &GameState,
    actor: PlayerId,
    at: Timestamp,
    r: &Ruleset,
) -> Result<(), GameError> {
    check_action_policy(s, actor, None, Some(Mission::Espionage), at, r, true)
}
fn check_action_policy(
    s: &GameState,
    actor: PlayerId,
    target: Option<PlayerId>,
    mission: Option<Mission>,
    at: Timestamp,
    r: &Ruleset,
    npc: bool,
) -> Result<(), GameError> {
    let w = world_facts(s).map_err(|_| GameError::PolicyUnavailable)?;
    let p = w
        .records
        .policies
        .get(&actor)
        .filter(|_| w.covered_players.contains(&actor))
        .ok_or(GameError::PolicyUnavailable)?;
    p.require_gameplay(at)?;
    if p.vacation.is_active() {
        return Err(GameError::ActorVacation);
    }
    if matches!(
        p.lifecycle,
        PlayerLifecycle::DeletionDraining | PlayerLifecycle::Removed
    ) {
        return Err(GameError::ActorDraining);
    }
    if let Some(target) = target {
        if mission == Some(Mission::Deploy) && actor != target {
            return Err(GameError::NotOwned);
        }
        let t = w
            .records
            .policies
            .get(&target)
            .filter(|_| w.covered_players.contains(&target))
            .ok_or(GameError::PolicyUnavailable)?;
        if t.vacation.is_active() {
            return Err(GameError::TargetVacation);
        }
        if t.lifecycle == PlayerLifecycle::Removed {
            return Err(GameError::NotFound);
        }
        if matches!(
            mission,
            None | Some(Mission::Espionage | Mission::Attack | Mission::DestroyMoon)
        ) {
            if actor == target {
                return Err(GameError::InvalidInput);
            }
            let a = value_completed_assets(&w.records.lots, actor)
                .map_err(|_| GameError::PolicyUnavailable)?;
            let b = value_completed_assets(&w.records.lots, target)
                .map_err(|_| GameError::PolicyUnavailable)?;
            let ai = inactivity(p.last_presence_at, at)
                .map_err(|_| GameError::PolicyUnavailable)?
                != Inactivity::Active;
            let bi = inactivity(t.last_presence_at, at)
                .map_err(|_| GameError::PolicyUnavailable)?
                != Inactivity::Active;
            let multiplier = r
                .artifact
                .world
                .as_ref()
                .ok_or(GameError::PolicyUnavailable)?
                .beginner_protection_multiplier;
            if target != vigil_recruiter(s.universe, s.epoch)
                && beginner_protected(a, b, ai, bi, multiplier)
                    .map_err(|_| GameError::PolicyUnavailable)?
            {
                return Err(GameError::BeginnerProtected);
            }
        }
    } else if !npc && !matches!(mission, Some(Mission::Harvest | Mission::Colonize)) {
        return Err(GameError::InvalidInput);
    }
    Ok(())
}

/// Private qualifying-contact snapshot. The existing world evidence journal owns retention.
/// No runtime counter, warning or sanction consumes this record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttackEvidence {
    pub kind: String,
    pub schema: u32,
    pub universe: UniverseId,
    pub epoch: Epoch,
    pub battle_or_destruction_id: InputId,
    pub attacker: PlayerId,
    pub fleet: FleetId,
    pub target_body: BodyId,
    pub target_owner: PlayerId,
    pub at_ms: Timestamp,
    pub contact_order: [i64; 2],
    pub outcome: BattleOutcome,
    pub target_presence_class: Inactivity,
    pub policy_hash: Hash,
    pub report: ReportId,
    pub debris_field: Option<OperationId>,
}
