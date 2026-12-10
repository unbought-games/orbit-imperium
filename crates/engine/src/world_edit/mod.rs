//! Explicit world edits reuse gameplay terms and authoritative asset lineage.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
mod assets;
mod document;
mod events;
mod queues;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldAssetValue {
    pub category: String,
    pub item: String,
    pub level: Option<u32>,
    pub quantity: i64,
    pub unit_value_micro: i64,
    pub rules_hash: Hash,
}
pub type EditResult<T> = Result<T, String>;
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldEdit {
    pub op: String,
    #[serde(default)]
    pub returning: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_reason: Option<MissionReturnReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colony: Option<GeneratedColony>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<Resources>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valuation: Option<Vec<WorldAssetValue>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence_age_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid: Option<Resources>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid_rules_hash: Option<Hash>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planet: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all_planets: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vacation: Option<bool>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub force_vacation: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operator_notes: Option<String>,
    #[serde(
        default,
        deserialize_with = "document::catalog_values",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub production: BTreeMap<String, i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrives_in: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_in: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub travel_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(
        default,
        deserialize_with = "document::catalog_values",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub resources: BTreeMap<String, i64>,
    #[serde(
        default,
        deserialize_with = "document::catalog_values",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub buildings: BTreeMap<String, i64>,
    #[serde(
        default,
        deserialize_with = "document::catalog_values",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub research: BTreeMap<String, i64>,
    #[serde(
        default,
        deserialize_with = "document::catalog_values",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub ships: BTreeMap<String, i64>,
    #[serde(
        default,
        deserialize_with = "document::catalog_values",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub defenses: BTreeMap<String, i64>,
    #[serde(
        default,
        deserialize_with = "document::catalog_values",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub missiles: BTreeMap<String, i64>,
}
pub fn coordinates(value: &str) -> EditResult<Coordinates> {
    let parts = value
        .split(':')
        .map(str::parse::<u32>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "planet must be galaxy:system:position")?;
    match parts.as_slice() {
        [g, s, p] if *g > 0 && *s > 0 && (1..=15).contains(p) => Ok(Coordinates {
            galaxy: *g,
            system: *s,
            position: *p,
        }),
        _ => Err(
            "planet must be galaxy:system:position (positive galaxy/system, position 1–15)".into(),
        ),
    }
}
pub fn coordinate_label(c: Coordinates) -> String {
    format!("{}:{}:{}", c.galaxy, c.system, c.position)
}
pub fn duration_ms(value: &str) -> EditResult<i64> {
    let split = value
        .find(|c: char| !c.is_ascii_digit())
        .ok_or("duration requires ms, s, m, h, or d")?;
    let (n, unit) = value.split_at(split);
    let scale = match unit.to_ascii_lowercase().as_str() {
        "ms" => 1,
        "s" => 1000,
        "m" => 60_000,
        "h" => 3_600_000,
        "d" => 86_400_000,
        _ => return Err("duration requires ms, s, m, h, or d".into()),
    };
    n.parse::<i64>()
        .ok()
        .and_then(|n| n.checked_mul(scale))
        .filter(|n| *n > 0 && *n <= MAX_WIRE_MS)
        .ok_or("duration outside supported range".into())
}
pub fn catalog_key<T: Copy + std::fmt::Debug>(
    name: &str,
    keys: impl IntoIterator<Item = T>,
) -> EditResult<T> {
    keys.into_iter()
        .find(|key| format!("{key:?}").eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("unknown or unavailable catalog item: {name}"))
}
pub fn canonical_map<T: Copy + Ord + std::fmt::Debug>(
    values: &BTreeMap<String, i64>,
    keys: impl IntoIterator<Item = T>,
) -> EditResult<BTreeMap<T, i64>> {
    let keys: Vec<_> = keys.into_iter().collect();
    let mut out = BTreeMap::new();
    for (name, n) in values {
        if *n < 0 {
            return Err(format!("{name}: value must be nonnegative"));
        }
        let key = catalog_key(name, keys.iter().copied())?;
        if out.insert(key, *n).is_some() {
            return Err(format!("duplicate case-insensitive identifier: {name}"));
        }
    }
    Ok(out)
}
pub fn planet_id(s: &GameState, label: &str) -> EditResult<BodyId> {
    let c = coordinates(label)?;
    s.bodies
        .values()
        .find(|b| b.kind == BodyKind::Planet && b.coordinates == c)
        .map(|b| b.id)
        .ok_or_else(|| format!("planet {label} does not exist"))
}

pub fn edit_world(
    state: &GameState,
    rules: &Ruleset,
    input: &OrderedInput,
    edit: &WorldEdit,
    owner: Option<PlayerId>,
) -> EditResult<ChangeSet> {
    edit_world_target(state, rules, input, edit, owner, None)
}

/// Address a specific owned body, including a moon sharing a planet's coordinates.
pub fn edit_owned_body(
    state: &GameState,
    rules: &Ruleset,
    input: &OrderedInput,
    edit: &WorldEdit,
    owner: PlayerId,
    body: BodyId,
) -> EditResult<ChangeSet> {
    if !matches!(edit.op.as_str(), "set" | "give")
        || state.bodies.get(&body).is_none_or(|b| b.owner != owner)
    {
        return Err("invalid owned body edit".into());
    }
    edit_world_target(state, rules, input, edit, Some(owner), Some(body))
}

fn edit_world_target(
    state: &GameState,
    rules: &Ruleset,
    input: &OrderedInput,
    edit: &WorldEdit,
    owner: Option<PlayerId>,
    target: Option<BodyId>,
) -> EditResult<ChangeSet> {
    let op = edit.op.to_ascii_lowercase();
    if matches!(op.as_str(), "attack" | "spy" | "transport") {
        let source = edit
            .from
            .as_deref()
            .ok_or("mission requires from coordinates")?;
        let origin = planet_id(state, source)?;
        if owner.is_some_and(|p| state.bodies[&origin].owner != p) {
            return Err(format!(
                "origin planet {source} does not belong to the selected user"
            ));
        }
        return events::mission(state, rules, input, edit);
    }
    let mut next = state.clone();
    let mut change = ChangeSet::new(state, input, rules);
    let ids = if let Some(target) = target {
        vec![target]
    } else if matches!(
        op.as_str(),
        "add-planet" | "s001-station" | "debris" | "s001-debris"
    ) {
        vec![]
    } else if let Some(label) = &edit.planet {
        let id = planet_id(state, label)?;
        if owner.is_some_and(|p| state.bodies[&id].owner != p) {
            return Err(format!(
                "planet {label} does not belong to the selected user"
            ));
        }
        vec![id]
    } else if edit.all_planets {
        let p = owner.ok_or("all_planets requires user")?;
        state
            .bodies
            .values()
            .filter(|b| b.owner == p)
            .map(|b| b.id)
            .collect()
    } else {
        vec![]
    };
    match op.as_str() {
        "set" | "give" | "ban" | "unban" => {
            let edits_assets = edit.stock.is_some()
                || edit.name.is_some()
                || !edit.resources.is_empty()
                || !edit.buildings.is_empty()
                || !edit.ships.is_empty()
                || !edit.defenses.is_empty()
                || !edit.missiles.is_empty();
            if ids.is_empty() && (edits_assets || !edit.production.is_empty()) {
                return Err(
                    "planet edits require coordinates or explicit all_planets with user".into(),
                );
            }
            let force_entry = edit.force_vacation
                && !next
                    .world
                    .as_ref()
                    .and_then(|w| owner.and_then(|p| w.records.policies.get(&p)))
                    .ok_or("forced vacation requires an empire")?
                    .vacation
                    .is_active();
            if edit.vacation.is_some() || force_entry {
                let player = owner.ok_or("vacation requires user")?;
                for b in next.bodies.values_mut().filter(|b| b.owner == player) {
                    b.checkpoint = settle_production(state, &state.bodies[&b.id], input.at, rules)
                        .map_err(|e| e.to_string())?;
                    b.revision += 1;
                }
            }
            for id in ids {
                if !edits_assets
                    && !edit.production.is_empty()
                    && state.bodies[&id].kind == BodyKind::Moon
                {
                    continue;
                }
                assets::edit_body(&mut next, rules, input, edit, id, op == "give")?;
            }
            if !edit.research.is_empty() {
                assets::edit_research(
                    &mut next,
                    rules,
                    input,
                    edit,
                    owner.ok_or("research requires user")?,
                    op == "give",
                )?;
            }
            if edit.activity.is_some()
                || edit.vacation.is_some()
                || force_entry
                || matches!(op.as_str(), "ban" | "unban")
            {
                let p = owner.ok_or("player policy requires user")?;
                let policy = next
                    .world
                    .as_mut()
                    .ok_or("missing world")?
                    .records
                    .policies
                    .get_mut(&p)
                    .ok_or("missing player policy")?;
                // This is a raw operator override, not a foreground ExitVacation.
                // Only explicit activity/presence_age edits reset the source age.
                if op == "ban" {
                    let duration =
                        duration_ms(edit.duration.as_deref().ok_or("ban requires duration")?)?;
                    policy.gameplay_ban_reason = Some(edit.ban_reason()?.into());
                    policy.gameplay_ban_until = Some(
                        input
                            .at
                            .checked_add(duration)
                            .filter(|at| *at <= MAX_WIRE_MS)
                            .ok_or("ban end outside supported time range")?,
                    );
                } else if op == "unban" {
                    policy.gameplay_ban_until = None;
                    policy.gameplay_ban_reason = None;
                }
                if force_entry {
                    policy.vacation = VacationState::Forced {
                        entered_at: input.at,
                        policy_hash: policy.policy_hash.clone(),
                    };
                }
                if let Some(v) = edit.vacation {
                    policy.vacation = if v {
                        VacationState::Active {
                            entered_at: input.at,
                            policy_hash: policy.policy_hash.clone(),
                        }
                    } else {
                        VacationState::default()
                    };
                }
                if let Some(a) = &edit.activity {
                    let age = match a.to_ascii_lowercase().as_str() {
                        "active" => 0,
                        "inactive" | "inactive7" => 8 * 86_400_000,
                        "inactive28" => 29 * 86_400_000,
                        _ => return Err("activity must be active, inactive7, or inactive28".into()),
                    };
                    policy.last_presence_at = input.at.saturating_sub(age).max(0);
                }
                policy.revision += 1;
            }
        }
        "finish" | "clear" | "queue" => {
            return events::queues(state, rules, input, edit, &ids, owner);
        }
        "add-planet" | "s001-station" => {
            return events::colony(
                state,
                rules,
                input,
                edit,
                owner.ok_or("add-planet requires user")?,
            );
        }
        "debris" | "s001-debris" => {
            let coord = coordinates(edit.planet.as_deref().ok_or("debris requires planet")?)?;
            if !rules
                .artifact
                .universe
                .as_ref()
                .ok_or("missing topology")?
                .contains(coord)
            {
                return Err("debris coordinates outside universe".into());
            }
            if let Some(old) = state
                .world
                .as_ref()
                .unwrap()
                .records
                .debris
                .values()
                .find(|f| f.coordinates == coord)
            {
                change
                    .cancelled_events
                    .push(ScheduledEvent::DebrisCleanupDue {
                        field: old.id,
                        generation: old.generation,
                    });
            }
            events::debris(&mut next, input, edit)?;
            let field = next
                .world
                .as_ref()
                .unwrap()
                .records
                .debris
                .values()
                .find(|f| f.coordinates == coord)
                .unwrap();
            change.events.push(NewEvent {
                id: InputId(derived_id(input.id, "debris-cleanup")),
                at: field.cleanup_at,
                event: ScheduledEvent::DebrisCleanupDue {
                    field: field.id,
                    generation: field.generation,
                },
            });
        }
        "report" => events::report(
            &mut next,
            rules,
            input,
            edit,
            owner.ok_or("report requires user")?,
        )?,
        _ => return Err(format!("unknown edit operation: {}", edit.op)),
    }
    if let Some(age) = edit.presence_age_ms {
        if age < 0 || age > input.at {
            return Err("presence age outside supported range".into());
        }
        let owner = owner.ok_or("presence age requires user")?;
        let policy = next
            .world
            .as_mut()
            .unwrap()
            .records
            .policies
            .get_mut(&owner)
            .ok_or("missing player")?;
        policy.last_presence_at = input.at - age;
        policy.revision += 1;
    }
    if let Some(player) = owner
        && (edit.vacation.is_some()
            || edit.force_vacation
            || edit.activity.is_some()
            || edit.presence_age_ms.is_some())
    {
        let policy = next
            .world
            .as_ref()
            .ok_or("missing world")?
            .records
            .policies
            .get(&player)
            .ok_or("missing player policy")?;
        if let Some(due) = policy
            .next_deletion_check(input.at)
            .map_err(|e| e.to_string())?
        {
            // Raw edits preserve presence unless explicitly changed. An overdue
            // source deadline must wake at the next safe order, never in the past.
            let next_order = input
                .at
                .checked_add(1)
                .filter(|at| *at <= MAX_WIRE_MS)
                .ok_or("cleanup check outside supported time range")?;
            crate::empire_deletion::schedule_empire_check(
                &mut change,
                input,
                player,
                due.max(next_order),
            );
        }
    }
    if let Some(values) = &edit.valuation {
        assets::restore_values(
            &mut next,
            rules,
            input,
            edit,
            owner.ok_or("valuation requires user")?,
            values,
        )?;
    }
    validate_completed_assets(&next).map_err(|e| e.to_string())?;
    for body in next.bodies.values() {
        validate_body(&next, body.id, rules).map_err(|e| e.to_string())?;
        let used: u64 = body.levels.values().map(|n| u64::from(*n)).sum();
        let capacity = body_field_capacity(body, rules).map_err(|e| e.to_string())?;
        if used > u64::from(capacity) {
            return Err(format!(
                "{}: buildings use {used} fields, planet has {}",
                coordinate_label(body.coordinates),
                capacity
            ));
        }
    }
    for (id, r) in &next.research {
        // The season installs staffed stations independently of the NPC's colony research.
        let stations = next
            .world
            .as_ref()
            .unwrap()
            .records
            .colonies
            .values()
            .filter(|c| c.s001_station && next.bodies.get(&c.body).is_some_and(|b| b.owner == *id))
            .count() as u64;
        let count = owned_planet_count(&next, *id).map_err(|e| e.to_string())? - stations;
        if count > 1
            && !colony_capacity_available(
                r.levels
                    .get(&ResearchId::Astrophysics)
                    .copied()
                    .unwrap_or(0),
                count - 1,
            )
        {
            return Err("Astrophysics is too low for existing colonies".into());
        }
    }
    change.bodies = next
        .bodies
        .values()
        .filter(|b| state.bodies.get(&b.id) != Some(*b))
        .cloned()
        .collect();
    change.production_settings = next
        .production_settings
        .values()
        .filter(|p| state.production_settings.get(&p.body) != Some(*p))
        .cloned()
        .collect();
    change.research = next
        .research
        .values()
        .filter(|r| state.research.get(&r.owner) != Some(*r))
        .cloned()
        .collect();
    change.inventories = next
        .inventories
        .iter()
        .filter(|n| !state.inventories.contains(n))
        .cloned()
        .collect();
    change.world = Some(WorldChanges {
        records: next.world.ok_or("missing world")?.records,
        score_deltas: vec![],
        audits: vec![serde_json::json!({"kind":"WorldEdit","operation":op})],
    });
    change.affected_viewers = state.players.keys().copied().collect::<BTreeSet<_>>();
    Ok(change)
}

/// Produce the normal body, genesis and owner updates for a seeded moon.
pub fn install_moon(
    s: &GameState,
    i: &OrderedInput,
    r: &Ruleset,
    parent: BodyId,
    diameter: u32,
) -> EditResult<ChangeSet> {
    let parent = s.bodies.get(&parent).ok_or("missing moon parent")?;
    if parent.kind != BodyKind::Planet
        || !s.coverage.owned_body_players.contains(&parent.owner)
        || !r.artifact.world.as_ref().is_some_and(|w| w.moons)
        || !(3605..=8944).contains(&diameter)
        || s.bodies
            .values()
            .any(|b| b.kind == BodyKind::Moon && b.coordinates == parent.coordinates)
    {
        return Err("invalid moon installation".into());
    }
    let mut records = s.world.as_ref().ok_or("missing world")?.records.clone();
    let mut change = ChangeSet::new(s, i, r);
    crate::moons::initialize_moon(i, parent, diameter, r, &mut change, &mut records);
    change.world = Some(WorldChanges {
        records,
        score_deltas: vec![],
        audits: vec![],
    });
    change.affected_viewers.insert(parent.owner);
    Ok(change)
}
