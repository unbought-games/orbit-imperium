//! Affiliation and war intervals used at the scheduled instant of contact.
//! Historical intervals matter when the worker settles a battle after a social change.
use crate::{DAY_MS, PlayerId, Timestamp, WorldRecords};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarLaunch {
    pub war: Uuid,
    pub attacker_record: i64,
    pub defender_record: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatWar {
    pub id: Uuid,
    pub declarer: Uuid,
    pub opponent: Uuid,
    pub starts_at: Timestamp,
    pub ends_at: Timestamp,
}

impl CombatWar {
    fn between(&self, a: Uuid, b: Uuid) -> bool {
        (a == self.declarer && b == self.opponent) || (b == self.declarer && a == self.opponent)
    }

    fn active(&self, at: Timestamp) -> bool {
        self.starts_at <= at && at < self.ends_at
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarMembership {
    pub first_record: i64,
    pub last_record: i64,
    pub player: PlayerId,
    pub alliance: Uuid,
    pub from: Timestamp,
    pub until: Option<Timestamp>,
    pub left_voluntarily: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarRelations {
    pub memberships: Vec<WarMembership>,
    pub wars: Vec<CombatWar>,
}

impl WorldRecords {
    pub fn war_with_viewer(
        &self,
        viewer: PlayerId,
        other: PlayerId,
        at: Timestamp,
    ) -> Option<&CombatWar> {
        self.war_relations.war_with_viewer(viewer, other, at)
    }
}

impl WarRelations {
    pub fn is_empty(&self) -> bool {
        self.wars.is_empty() && self.memberships.is_empty()
    }

    fn member(&self, player: PlayerId, at: Timestamp) -> Option<&WarMembership> {
        self.memberships
            .iter()
            .find(|m| m.player == player && m.from <= at && m.until.is_none_or(|end| at < end))
    }

    /// Public active or upcoming war for the players' affiliations at the given time.
    pub fn war_with_viewer(
        &self,
        viewer: PlayerId,
        other: PlayerId,
        at: Timestamp,
    ) -> Option<&CombatWar> {
        let a = self.member(viewer, at)?;
        let b = self.member(other, at)?;
        self.wars
            .iter()
            .filter(|w| {
                w.between(a.alliance, b.alliance) && w.ends_at > at && w.starts_at < w.ends_at
            })
            .min_by_key(|w| w.starts_at)
    }

    pub fn launch_protection(
        &self,
        attacker: PlayerId,
        defender: PlayerId,
        at: Timestamp,
    ) -> Option<WarLaunch> {
        let war = self
            .war_with_viewer(attacker, defender, at)
            .filter(|w| w.active(at))?;
        Some(WarLaunch {
            war: war.id,
            attacker_record: self.member(attacker, at)?.last_record,
            defender_record: self.member(defender, at)?.last_record,
        })
    }

    #[cfg(test)]
    fn exempt_war(
        &self,
        attacker: PlayerId,
        defender: PlayerId,
        launch: Timestamp,
        impact: Timestamp,
    ) -> Option<Uuid> {
        self.exempt_fleet(
            attacker,
            defender,
            self.launch_protection(attacker, defender, launch).as_ref(),
            impact,
        )
    }

    pub fn exempt_fleet(
        &self,
        attacker: PlayerId,
        defender: PlayerId,
        launch: Option<&WarLaunch>,
        impact: Timestamp,
    ) -> Option<Uuid> {
        if let Some(war) = self
            .war_with_viewer(attacker, defender, impact)
            .filter(|w| w.active(impact))
        {
            return Some(war.id);
        }
        let launch = launch?;
        let war = self.wars.iter().find(|w| w.id == launch.war)?;
        let term = |player, record| {
            self.memberships
                .iter()
                .find(|m| m.player == player && (m.first_record..=m.last_record).contains(&record))
        };
        let a = term(attacker, launch.attacker_record)?;
        let b = term(defender, launch.defender_record)?;
        if a.left_voluntarily && a.until.is_some_and(|end| end <= impact) {
            return None;
        }
        // The first loss of protection starts the clock. Further changes cannot extend it.
        let end = a
            .until
            .unwrap_or(war.ends_at)
            .min(b.until.unwrap_or(war.ends_at))
            .min(war.ends_at);
        (impact < end.saturating_add(DAY_MS)).then_some(war.id)
    }

    /// Project the consequence for the confirmation shown before a member leaves.
    pub fn after_departure(mut self, player: PlayerId, at: Timestamp) -> Self {
        for m in &mut self.memberships {
            if m.player == player && m.from <= at && m.until.is_none_or(|end| at < end) {
                m.until = Some(at);
                m.left_voluntarily = true;
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ATTACKER: PlayerId = PlayerId(Uuid::from_u128(1));
    const DEFENDER: PlayerId = PlayerId(Uuid::from_u128(2));
    const WAR: Uuid = Uuid::from_u128(9);
    fn facts() -> WarRelations {
        let m = |player, side| WarMembership {
            player,
            first_record: side as i64,
            last_record: side as i64,
            alliance: Uuid::from_u128(side),
            from: 0,
            until: None,
            left_voluntarily: false,
        };
        WarRelations {
            memberships: vec![m(ATTACKER, 3), m(DEFENDER, 4)],
            wars: vec![CombatWar {
                id: WAR,
                declarer: Uuid::from_u128(3),
                opponent: Uuid::from_u128(4),
                starts_at: DAY_MS,
                ends_at: 15 * DAY_MS,
            }],
        }
    }
    #[test]
    fn impact_during_war_uses_current_opposing_memberships() {
        let mut f = facts();
        f.memberships[0].from = DAY_MS;
        assert_eq!(f.exempt_war(ATTACKER, DEFENDER, 10, DAY_MS - 1), None);
        assert_eq!(f.exempt_war(ATTACKER, DEFENDER, 10, DAY_MS), Some(WAR));
        assert_eq!(f.exempt_war(DEFENDER, ATTACKER, 10, DAY_MS), Some(WAR));
        assert_eq!(
            f.exempt_war(PlayerId::default(), DEFENDER, DAY_MS, DAY_MS),
            None
        );
    }
    #[test]
    fn peace_protects_only_wartime_launches_within_a_day() {
        let f = facts();
        let end = 15 * DAY_MS;
        assert_eq!(
            f.exempt_war(ATTACKER, DEFENDER, DAY_MS, end + DAY_MS - 1),
            Some(WAR)
        );
        assert_eq!(f.exempt_war(ATTACKER, DEFENDER, DAY_MS, end + DAY_MS), None);
        assert_eq!(f.exempt_war(ATTACKER, DEFENDER, DAY_MS - 1, end), None);
        assert_eq!(f.exempt_war(ATTACKER, DEFENDER, end, end + 1), None);
    }
    #[test]
    fn voluntary_attacker_departure_loses_grace_but_involuntary_and_target_departure_preserve_it() {
        let launch = DAY_MS;
        let exit = 2 * DAY_MS;
        let mut f = facts();
        f.memberships[0].until = Some(exit);
        assert_eq!(f.exempt_war(ATTACKER, DEFENDER, launch, exit), Some(WAR));
        assert_eq!(f.exempt_war(ATTACKER, DEFENDER, exit, exit + 1), None);
        f.wars[0].ends_at = exit + DAY_MS / 2;
        assert_eq!(
            f.exempt_war(ATTACKER, DEFENDER, launch, exit + DAY_MS),
            None
        );
        let f = facts().after_departure(ATTACKER, exit);
        assert_eq!(f.exempt_war(ATTACKER, DEFENDER, launch, exit), None);
        assert_eq!(
            f.exempt_war(DEFENDER, ATTACKER, launch, exit + DAY_MS - 1),
            Some(WAR)
        );
        assert_eq!(f.exempt_war(DEFENDER, ATTACKER, exit, exit + 1), None);
    }
}
