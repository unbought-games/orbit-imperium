use super::*;
use crate::DAY_MS;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WarAlliance {
    pub id: Uuid,
    pub name: String,
    pub tag: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AllianceWar {
    pub id: Uuid,
    pub declarer: WarAlliance,
    pub opponent: WarAlliance,
    pub declared_at: i64,
    pub starts_at: i64,
    pub ends_at: i64,
    pub truce_until: i64,
    pub peace_offered_by: Option<Uuid>,
    pub end_reason: Option<String>,
    pub ended_by: Option<Uuid>,
}

impl AllianceWar {
    pub const TRUCE_MS: i64 = 7 * DAY_MS;

    pub fn declare(
        id: Uuid,
        declarer: WarAlliance,
        opponent: WarAlliance,
        at: i64,
    ) -> Result<Self, AllianceError> {
        if declarer.id == opponent.id {
            return Err(AllianceError::Conflict("same alliance".into()));
        }
        policy::timestamp(at)?;
        let starts_at = at + DAY_MS;
        let ends_at = starts_at + 14 * DAY_MS;
        let truce_until = ends_at + Self::TRUCE_MS;
        policy::timestamp(truce_until)?;
        Ok(Self {
            id,
            declarer,
            opponent,
            declared_at: at,
            starts_at,
            ends_at,
            truce_until,
            peace_offered_by: None,
            end_reason: None,
            ended_by: None,
        })
    }

    pub fn other(&self, alliance: Uuid) -> Result<&WarAlliance, AllianceError> {
        if alliance == self.declarer.id {
            Ok(&self.opponent)
        } else if alliance == self.opponent.id {
            Ok(&self.declarer)
        } else {
            Err(AllianceError::Forbidden)
        }
    }

    /// The calling alliance has already authorized its officer and validated the
    /// alliance revision. Check the pair, proposal and exact deadline here.
    pub fn negotiate(&mut self, action: &AllianceAction, at: i64) -> Result<(), AllianceError> {
        use AllianceAction::*;
        let (actor, war) = match action {
            OfferPeace { alliance, war }
            | AcceptPeace { alliance, war }
            | DeclinePeace { alliance, war }
            | SurrenderWar { alliance, war } => (*alliance, *war),
            _ => {
                return Err(AllianceError::InvalidInput(
                    "expected a war negotiation".into(),
                ));
            }
        };
        let other = self.other(actor)?.id;
        if war != self.id
            || self.end_reason.is_some()
            || !(self.declared_at..self.ends_at).contains(&at)
        {
            return Err(AllianceError::Conflict("war is over or unavailable".into()));
        }
        match action {
            OfferPeace { .. } if self.peace_offered_by.is_none() => {
                self.peace_offered_by = Some(actor)
            }
            DeclinePeace { .. } if self.peace_offered_by == Some(other) => {
                self.peace_offered_by = None
            }
            AcceptPeace { .. } if self.peace_offered_by == Some(other) => {
                self.end(actor, at, "peace")
            }
            SurrenderWar { .. } => self.end(actor, at, "surrender"),
            _ => return Err(AllianceError::Conflict("peace offer changed".into())),
        }
        Ok(())
    }

    pub fn disband(&mut self, alliance: Uuid, at: i64) -> Result<(), AllianceError> {
        self.other(alliance)?;
        if self.end_reason.is_some() || at >= self.ends_at {
            return Err(AllianceError::Conflict("war is over".into()));
        }
        self.end(alliance, at.max(self.declared_at), "disbanded");
        Ok(())
    }

    fn end(&mut self, alliance: Uuid, at: i64, reason: &str) {
        self.ends_at = at;
        self.truce_until = at + Self::TRUCE_MS;
        self.peace_offered_by = None;
        self.ended_by = Some(alliance);
        self.end_reason = Some(reason.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AllianceAction::*;
    fn party(n: u128) -> WarAlliance {
        WarAlliance {
            id: Uuid::from_u128(n),
            name: format!("Alliance {n}"),
            tag: format!("A{n:02}"),
        }
    }

    #[test]
    fn notice_can_end_by_surrender_but_only_a_party_can_end_the_war() {
        let id = Uuid::from_u128(99);
        let a = party(1).id;
        let mut w = AllianceWar::declare(id, party(1), party(2), 1000).unwrap();
        assert!(AllianceWar::declare(id, party(1), party(1), 1000).is_err());
        assert!(
            w.negotiate(
                &SurrenderWar {
                    alliance: party(3).id,
                    war: id
                },
                1001
            )
            .is_err()
        );
        w.negotiate(
            &OfferPeace {
                alliance: a,
                war: id,
            },
            1001,
        )
        .unwrap();
        w.negotiate(
            &SurrenderWar {
                alliance: a,
                war: id,
            },
            1002,
        )
        .unwrap();
        assert_eq!(w.peace_offered_by, None);
        assert_eq!((w.ends_at, w.truce_until), (1002, 1002 + 7 * DAY_MS));
        assert!(w.ends_at < w.starts_at);
        assert_eq!(w.end_reason.as_deref(), Some("surrender"));
        assert_eq!(w.ended_by, Some(a));
        // A delayed empire-deletion event cannot rewrite an accepted surrender.
        assert!(w.disband(a, 1001).is_err());
        assert_eq!(w.end_reason.as_deref(), Some("surrender"));
    }
}
