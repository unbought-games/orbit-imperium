//! Rolling attack contacts for a single attacker. Stable body IDs distinguish
//! moons, planets and replacement bodies at the same coordinates.
use crate::{BattleOutcome, BodyId, DAY_MS, Inactivity, Mission, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const BASHING_LIMIT: usize = 6;

#[derive(Serialize)]
pub struct BashingWarning {
    pub rule: &'static str,
}

pub const BASHING_WARNING: BashingWarning = BashingWarning {
    rule: include_str!("../../../rules/reference/bashing.txt"),
};

pub(crate) fn qualifying_attack_contact(
    mission: Mission,
    presence: Inactivity,
    outcome: &BattleOutcome,
) -> bool {
    presence == Inactivity::Active
        && match mission {
            Mission::DestroyMoon => true,
            Mission::Attack => matches!(
                outcome,
                BattleOutcome::AttackerVictory | BattleOutcome::Draw
            ),
            _ => false,
        }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RecentAttackContacts(BTreeMap<BodyId, Vec<Timestamp>>);

impl RecentAttackContacts {
    pub fn count(&self, target: BodyId, at: Timestamp) -> usize {
        self.0.get(&target).map_or(0, |times| {
            times
                .iter()
                .filter(|&&time| time > at - DAY_MS && time <= at)
                .count()
        })
    }

    /// Called once per attacking player in a resolved battle, even when
    /// several of that player's fleets took part.
    pub fn record(&mut self, target: BodyId, at: Timestamp) {
        self.0.retain(|_, times| {
            times.retain(|time| *time > at - DAY_MS);
            !times.is_empty()
        });
        self.0.entry(target).or_default().push(at);
    }
}

/// Only the attacker's own past contacts and pending flights contribute to
/// this advisory. Allow for a new fast flight overtaking a slower wave.
pub(crate) fn bashing_risk(
    records: &crate::WorldRecords,
    owner: crate::PlayerId,
    intent: &crate::FleetIntent,
    at: Timestamp,
    duration: i64,
) -> Result<bool, crate::GameError> {
    use crate::*;
    use std::collections::BTreeSet;
    let MissionDestination::Body {
        id, expected_owner, ..
    } = intent.destination
    else {
        return Ok(false);
    };
    if !matches!(intent.mission, Mission::Attack | Mission::DestroyMoon) {
        return Ok(false);
    }
    let arrival = match intent.attack_group {
        Some(group) => {
            let group = records
                .attack_groups
                .get(&group)
                .ok_or(GameError::AttackGroupClosed)?;
            joined_arrival(at, group.arrival_at, duration)?
        }
        None => at.checked_add(duration).ok_or(GameError::NumericRange)?,
    };
    let mut times = records
        .attack_contacts
        .get(&owner)
        .and_then(|contacts| contacts.0.get(&id))
        .cloned()
        .unwrap_or_default();
    let mut groups = BTreeSet::new();
    let exempt = |launch, impact| {
        records
            .war_relations
            .exempt_fleet(owner, expected_owner, launch, impact)
            .is_some()
    };
    let stamp = records
        .war_relations
        .launch_protection(owner, expected_owner, at);
    let mut count_proposal = !exempt(stamp.as_ref(), arrival);
    for fleet in records.fleets.values().filter(|f| {
        f.owner == owner
            && f.leg == MissionLeg::Outbound
            && f.intent.destination == intent.destination
            && matches!(f.intent.mission, Mission::Attack | Mission::DestroyMoon)
    }) {
        if let Some(group) = fleet_attack_group(records, fleet.id) {
            if Some(group.id) == intent.attack_group {
                // Joining can delay this player's existing fleets in the same group.
                count_proposal |= !exempt(fleet.war_launch.as_ref(), arrival);
            } else if !exempt(fleet.war_launch.as_ref(), group.arrival_at)
                && groups.insert(group.id)
            {
                times.push(group.arrival_at);
            }
        } else if !exempt(fleet.war_launch.as_ref(), fleet.due_at) {
            times.push(fleet.due_at);
        }
    }
    Ok(count_proposal && would_exceed_limit(times, arrival))
}

fn would_exceed_limit(mut times: Vec<Timestamp>, arrival: Timestamp) -> bool {
    times.push(arrival);
    times.sort_unstable();
    times.windows(BASHING_LIMIT + 1).any(|contacts| {
        let first = contacts[0];
        let last = contacts[BASHING_LIMIT];
        first <= arrival && arrival <= last && last - first < DAY_MS
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BashingBanHistory {
    pub count: u64,
    pub last_applied_at: Timestamp,
}

/// Previous offenses count only bans recorded in the bashing category for
/// this empire. Changing this ladder affects subsequent decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BashingPenalty {
    pub duration_ms: i64,
    pub force_vacation: bool,
}

pub fn bashing_penalty(previous_bashing_bans: u64) -> BashingPenalty {
    let days = match previous_bashing_bans {
        0 => 1,
        1 => 3,
        _ => 7,
    };
    BashingPenalty {
        duration_ms: days * DAY_MS,
        force_vacation: previous_bashing_bans < 3,
    }
}

/// A battle has already settled when this runs. Its losses, loot and return
/// orders belong to the same transaction as the new moderation decision.
pub(crate) fn impose_bashing_ban(
    state: &crate::GameState,
    input: &crate::OrderedInput,
    rules: &crate::Ruleset,
    changes: &mut crate::ChangeSet,
    records: &mut crate::WorldRecords,
    player: crate::PlayerId,
    target: &crate::Body,
) -> Result<serde_json::Value, crate::transition::Fault> {
    use crate::{transition::invariant, *};
    let prior = records.bashing_bans.get(&player).map_or(0, |h| h.count);
    let penalty = bashing_penalty(prior);
    let policy = records
        .policies
        .get_mut(&player)
        .ok_or_else(|| invariant("missing bashing offender"))?;
    if penalty.force_vacation && !policy.vacation.is_active() {
        if !state.coverage.owned_body_players.contains(&player) {
            return Err(invariant("incomplete body coverage for forced vacation"));
        }
        for body in state.bodies.values().filter(|body| body.owner == player) {
            let mut settled = body.clone();
            settled.checkpoint = settle_production(state, body, input.at, rules)?;
            settled.revision = settled
                .revision
                .checked_add(1)
                .ok_or(GameError::NumericRange)?;
            changes.bodies.push(settled);
        }
        policy.vacation = VacationState::Forced {
            entered_at: input.at,
            policy_hash: policy.policy_hash.clone(),
        };
    }
    policy.revision = policy
        .revision
        .checked_add(1)
        .ok_or(GameError::NumericRange)?;
    let until = deadline(input.at, penalty.duration_ms)?;
    let pos = target.coordinates;
    let kind = if target.kind == BodyKind::Moon {
        "moon"
    } else {
        "planet"
    };
    let reason = format!(
        "You exceeded the bashing limit of six qualifying attacks on the {kind} at [{}:{}:{}] in 24 hours.",
        pos.galaxy, pos.system, pos.position
    );
    // An outstanding order can violate the rule while a different category
    // already restricts this empire. Keep the later deadline in force.
    if policy.gameplay_ban_until.is_none_or(|old| old <= until) {
        policy.gameplay_ban_until = Some(until);
        policy.gameplay_ban_category = Some(BanCategory::Bashing);
        policy.gameplay_ban_reason = Some(reason.clone().into());
    }
    records.bashing_bans.insert(
        player,
        BashingBanHistory {
            count: prior.checked_add(1).ok_or(GameError::NumericRange)?,
            last_applied_at: input.at,
        },
    );
    changes.affected_viewers.insert(player);
    Ok(serde_json::json!({
        "kind":"BashingBan", "player":player, "sequence":input.sequence,
        "until":until, "reason":reason, "category":BanCategory::Bashing,
        "force_vacation":penalty.force_vacation, "source_battle":input.id,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fourth_and_subsequent_bans_drop_vacation_but_keep_seven_days() {
        for (prior, days, force_vacation) in [
            (0, 1, true),
            (1, 3, true),
            (2, 7, true),
            (3, 7, false),
            (99, 7, false),
        ] {
            assert_eq!(
                bashing_penalty(prior),
                BashingPenalty {
                    duration_ms: days * DAY_MS,
                    force_vacation
                }
            );
        }
    }

    #[test]
    fn warning_checks_waves_before_and_after_the_proposed_arrival() {
        assert!(!would_exceed_limit(vec![1; 5], 2));
        assert!(would_exceed_limit(vec![1; 6], 2));
        assert!(would_exceed_limit(vec![3; 6], 2));
        assert!(!would_exceed_limit(vec![1; 7], DAY_MS + 1));
        assert!(would_exceed_limit(vec![1; 6], DAY_MS));
    }
}
