//! Unpaid intentions travel with the active job. Only the ordinary start path
//! can commit resources, facilities and a deadline for the next level.
use crate::transition::{Fault, invariant};
use crate::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedBuilding {
    pub building: Building,
    pub action: BuildingAction,
    pub target_level: u32,
    #[serde(with = "resource_wire")]
    pub cost: Resources,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedResearch {
    pub host: BodyId,
    pub research: ResearchId,
    pub target_level: u32,
    #[serde(with = "resource_wire")]
    pub cost: Resources,
}

enum Lane<'a> {
    Building(&'a Construction),
    Research(&'a ResearchOperation),
}

impl<'a> Lane<'a> {
    fn for_request(state: &'a GameState, actor: Actor, request: &QuoteRequest) -> Option<Self> {
        let Actor::Player(owner) = actor else {
            return None;
        };
        match request {
            QuoteRequest::Upgrade { body, .. } | QuoteRequest::Demolition { body, .. } => state
                .constructions
                .values()
                .find(|op| {
                    op.body == *body && op.owner == owner && op.status == ConstructionStatus::Active
                })
                .map(Self::Building),
            QuoteRequest::Research { host, .. }
                if state.bodies.get(host).is_some_and(|b| b.owner == owner) =>
            {
                state
                    .research_operations
                    .values()
                    .find(|op| op.owner == owner && op.status == ResearchStatus::Active)
                    .map(Self::Research)
            }
            _ => None,
        }
    }

    fn position(&self) -> usize {
        2 + match self {
            Self::Building(op) => op.waiting.len(),
            Self::Research(op) => op.waiting.len(),
        }
    }

    fn identity(&self) -> (OperationId, i64) {
        match self {
            Self::Building(op) => (op.id, op.revision),
            Self::Research(op) => (op.id, op.revision),
        }
    }

    /// Inspect the candidate at its place in this lane. Other lanes are independent.
    fn project(&self, state: &mut GameState, rules: &Ruleset) -> Result<(), InvariantError> {
        match self {
            Self::Building(op) => {
                let body = state
                    .bodies
                    .get_mut(&op.body)
                    .ok_or_else(|| InvariantError("missing queue body".into()))?;
                body.levels.insert(op.building, op.target_level);
                for entry in &op.waiting {
                    body.levels.insert(entry.building, entry.target_level);
                }
                if body.retained_capacity.is_some() {
                    body.retained_capacity = Some(body_storage_capacity(body, rules)?);
                }
                state.constructions.remove(&op.id);
            }
            Self::Research(op) => {
                let levels = &mut state
                    .research
                    .get_mut(&op.owner)
                    .ok_or_else(|| InvariantError("missing queue research".into()))?
                    .levels;
                levels.insert(op.research, op.target_level);
                for entry in &op.waiting {
                    levels.insert(entry.research, entry.target_level);
                }
                state.research_operations.remove(&op.id);
            }
        }
        Ok(())
    }
}

pub fn inspect_development_order(
    state: &GameState,
    actor: Actor,
    request: &QuoteRequest,
    at: Timestamp,
    rules: &Ruleset,
) -> Result<ProgressionInspection, InvariantError> {
    let Some(lane) = Lane::for_request(state, actor, request) else {
        return inspect_progression(state, actor, request, at, rules);
    };
    let depth = rules
        .artifact
        .progression
        .as_ref()
        .ok_or_else(|| InvariantError("missing progression rules".into()))?
        .development_queue_depth;
    // Validate the source before removing its active operation for projection.
    let subject = match &lane {
        Lane::Building(op) => op.body,
        Lane::Research(op) => op.host,
    };
    let active_body = validate_body(state, subject, rules)?
        .ok_or_else(|| InvariantError("missing active queue host".into()))?;
    validate_progression_collections(state, active_body)?;
    let position = lane.position();
    let mut future = state.clone();
    lane.project(&mut future, rules)?;
    let mut inspection = inspect_progression(&future, actor, request, at, rules)?;
    inspection.queue_position = Some(position);
    // A quote for the immediate action must never silently turn into a waiting
    // order, or vice versa. Revision also binds the complete plan the player saw.
    inspection.terms_hash = inspection
        .terms_hash
        .map(|base| hash(&("development-queue", lane.identity(), position, base)));
    inspection.estimates = None;
    inspection.blockers.retain(|b| {
        !matches!(
            b.code,
            GameError::InsufficientResources | GameError::LabLocked | GameError::YardLocked
        )
    });
    if position > depth {
        inspection
            .blockers
            .insert(0, crate::progression::block(GameError::QueueCapacity));
    }
    Ok(inspection)
}

pub(crate) fn enqueue(
    s: &GameState,
    i: &OrderedInput,
    r: &Ruleset,
    q: &QuoteRequest,
    expected: &Hash,
    c: &mut ChangeSet,
) -> Result<bool, Fault> {
    let Some(lane) = Lane::for_request(s, i.actor, q) else {
        return Ok(false);
    };
    let inspection = inspect_development_order(s, i.actor, q, i.at, r)?;
    if inspection
        .terms_hash
        .as_ref()
        .is_some_and(|actual| actual != expected)
    {
        // A start quoted immediately before a concurrent start retains its
        // ordinary busy response and can never become an unplanned order.
        let immediate = inspect_progression(s, i.actor, q, i.at, r)?;
        if immediate.terms_hash.as_ref() == Some(expected)
            && let Some(blocker) = immediate.blockers.first()
        {
            return Err(blocker.code.clone().into());
        }
        return Err(GameError::QuoteChanged.into());
    }
    if let Some(blocker) = inspection.blockers.first() {
        return Err(blocker.code.clone().into());
    }
    match (lane, inspection.terms) {
        (
            Lane::Building(op),
            Some(ProgressionMaterial::Building {
                building,
                action,
                target_level,
                paid,
                ..
            }),
        ) => {
            let mut op = op.clone();
            op.waiting.push(PlannedBuilding {
                building,
                action,
                target_level,
                cost: paid,
            });
            op.revision = crate::numeric::add(op.revision, 1)?;
            c.affected_viewers.insert(op.owner);
            c.constructions.push(op);
        }
        (
            Lane::Research(op),
            Some(ProgressionMaterial::Research {
                host,
                research,
                target_level,
                paid,
                ..
            }),
        ) => {
            let mut op = op.clone();
            op.waiting.push(PlannedResearch {
                host,
                research,
                target_level,
                cost: paid,
            });
            op.revision = crate::numeric::add(op.revision, 1)?;
            c.affected_viewers.insert(op.owner);
            c.research_operations.push(op);
        }
        _ => return Err(invariant("queue order lacks matching terms")),
    }
    Ok(true)
}

pub(crate) fn trim(
    s: &GameState,
    i: &OrderedInput,
    operation: OperationId,
    keep: usize,
    revision: i64,
    c: &mut ChangeSet,
) -> Result<(), Fault> {
    fn check(
        actor: Actor,
        owner: PlayerId,
        active: bool,
        actual: i64,
        expected: i64,
        keep: usize,
        len: usize,
    ) -> Result<(), Fault> {
        if actor != Actor::Player(owner) {
            return Err(GameError::NotOwned.into());
        }
        if !active {
            return Err(GameError::OperationNotActive.into());
        }
        if actual != expected {
            return Err(GameError::QuoteChanged.into());
        }
        if keep >= len {
            return Err(GameError::InvalidInput.into());
        }
        Ok(())
    }
    if !s.coverage.operations.contains(&operation)
        || !s.coverage.research_operation_ids.contains(&operation)
    {
        return Err(invariant("uncovered development queue"));
    }
    if let Some(op) = s.constructions.get(&operation) {
        check(
            i.actor,
            op.owner,
            op.status == ConstructionStatus::Active,
            op.revision,
            revision,
            keep,
            op.waiting.len(),
        )?;
        let mut op = op.clone();
        op.waiting.truncate(keep);
        op.revision = crate::numeric::add(op.revision, 1)?;
        c.affected_viewers.insert(op.owner);
        c.constructions.push(op);
    } else {
        let op = s
            .research_operations
            .get(&operation)
            .ok_or(GameError::NotFound)?;
        check(
            i.actor,
            op.owner,
            op.status == ResearchStatus::Active,
            op.revision,
            revision,
            keep,
            op.waiting.len(),
        )?;
        let mut op = op.clone();
        op.waiting.truncate(keep);
        op.revision = crate::numeric::add(op.revision, 1)?;
        c.affected_viewers.insert(op.owner);
        c.research_operations.push(op);
    }
    Ok(())
}

/// Start against the post-completion state using the same quote, payment,
/// validation and scheduling as an immediate player start, without creating
/// foreground activity. Both transitions are committed in one transaction.
pub(crate) fn advance(
    s: &GameState,
    i: &OrderedInput,
    r: &Ruleset,
    c: &mut ChangeSet,
) -> Result<Option<MissionReport>, Fault> {
    let (owner, body, item, request, target, cost, cleared) = if let Some(op) =
        c.constructions.first_mut()
        && let Some(entry) = op.waiting.first()
    {
        let request = match entry.action {
            BuildingAction::Upgrade => QuoteRequest::Upgrade {
                body: op.body,
                building: entry.building,
            },
            BuildingAction::Demolition => QuoteRequest::Demolition {
                body: op.body,
                building: entry.building,
            },
        };
        (
            op.owner,
            op.body,
            CatalogKey::Building(entry.building),
            request,
            entry.target_level,
            entry.cost,
            op.waiting.len(),
        )
    } else if let Some(op) = c.research_operations.first()
        && let Some(entry) = op.waiting.first()
    {
        (
            op.owner,
            entry.host,
            CatalogKey::Research(entry.research),
            QuoteRequest::Research {
                host: entry.host,
                research: entry.research,
            },
            entry.target_level,
            entry.cost,
            op.waiting.len(),
        )
    } else {
        return Ok(None);
    };

    let mut next = s.clone();
    c.apply_to(&mut next)?;
    if let Some(world) = &mut next.world {
        crate::valuation::progression_valuation(s, r, c, &mut world.records, None)?;
    }
    let actor = Actor::Player(owner);
    let start = || -> Result<ChangeSet, Fault> {
        // Complete owned-body coverage proves a previously chosen host may
        // have been abandoned while this research was waiting.
        if !next.bodies.get(&body).is_some_and(|b| b.owner == owner) {
            return Err(GameError::NotFound.into());
        }
        let inspected = inspect_progression(&next, actor, &request, i.at, r)?;
        if let Some(blocker) = inspected.blockers.first() {
            return Err(blocker.code.clone().into());
        }
        let terms = inspected
            .terms
            .ok_or_else(|| invariant("missing successor terms"))?;
        let actual = match terms {
            ProgressionMaterial::Building { target_level, .. }
            | ProgressionMaterial::Research { target_level, .. } => target_level,
            _ => return Err(invariant("invalid successor terms")),
        };
        if actual != target || terms.paid() != cost {
            return Err(GameError::QuoteChanged.into());
        }
        let expected_terms_hash = inspected
            .terms_hash
            .ok_or_else(|| invariant("missing successor quote"))?;
        let due_at = inspected
            .estimates
            .ok_or_else(|| invariant("missing successor deadline"))?
            .final_due_at;
        let mut started = ChangeSet::new(&next, i, r);
        crate::progression::start_level(
            &next,
            i,
            r,
            terms,
            &expected_terms_hash,
            due_at,
            &mut started,
        )?;
        if let Some(world) = &next.world {
            crate::valuation::validate_committed_value_capacity(
                &next,
                &started,
                &world.records,
                Some(r),
            )?;
        }
        Ok(started)
    };
    let started = start();
    let mut buildings = c
        .constructions
        .first_mut()
        .map(|op| std::mem::take(&mut op.waiting))
        .unwrap_or_default();
    let mut technologies = c
        .research_operations
        .first_mut()
        .map(|op| std::mem::take(&mut op.waiting))
        .unwrap_or_default();
    let mut started = match started {
        Err(Fault::Game(reason)) => {
            let id = ReportId(derived_id(i.id, "development-queue-cleared"));
            let payload = serde_json::json!({
                "kind": "DevelopmentQueueCleared",
                "body": body,
                "item": item,
                "target_level": target,
                "reason": reason,
                "cleared": cleared,
            });
            return Ok(Some(MissionReport {
                id,
                event: i.id,
                kind: "DevelopmentQueueCleared".into(),
                at: i.at,
                fleet: None,
                rules_hash: r.hash.clone(),
                payloads: [(owner, payload)].into(),
            }));
        }
        Err(e) => return Err(e),
        Ok(c) => c,
    };
    if let Some(op) = started.constructions.first_mut() {
        op.waiting = buildings.split_off(1);
    }
    if let Some(op) = started.research_operations.first_mut() {
        op.waiting = technologies.split_off(1);
    }
    for mut body in started.bodies {
        if let Some(existing) = c.bodies.iter_mut().find(|b| b.id == body.id) {
            // One persisted row replacement at this ordered instant.
            body.revision = existing.revision;
            *existing = body;
        } else {
            c.bodies.push(body);
        }
    }
    c.events.extend(started.events);
    c.constructions.extend(started.constructions);
    c.research_operations.extend(started.research_operations);
    Ok(None)
}
