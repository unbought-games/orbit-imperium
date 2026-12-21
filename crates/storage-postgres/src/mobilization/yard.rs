use super::*;
use ShipType::*;
use serde::Serialize;

#[derive(Serialize)]
pub(super) struct Yard {
    pub planet: Uuid,
    pub quote: Uuid,
    name: String,
    coordinates: String,
    level: u32,
    fields: u32,
    until: Option<i64>,
    pub ready: bool,
    pub freight: i64,
    pub jobs: Vec<Job>,
    pub aid: Resources,
    pub value: Resources,
}

#[derive(Serialize)]
pub(super) struct Job {
    item: String,
    before: i64,
    after: i64,
    cost: Resources,
    short: Resources,
}

pub(super) fn whole(stock: Resources) -> Resources {
    Resources::from_values(stock.values().map(|n| n / SCALE))
}

pub(super) fn shortage(cost: Resources, stock: Resources) -> Resources {
    let mut values = cost.values();
    for (n, have) in values.iter_mut().zip(stock.values()) {
        *n = (*n - have).max(0);
    }
    Resources::from_values(values)
}

fn freight(s: &GameState, b: &Body, r: &Ruleset) -> Result<i64> {
    let stacks = s
        .inventories
        .iter()
        .filter_map(|x| {
            if x.body != b.id || x.owner != b.owner {
                return None;
            }
            match x.item {
                ManufacturedItem::Ship(ship_type @ (SmallCargo | LargeCargo)) => Some(ShipStack {
                    ship_type,
                    owner: x.owner,
                    count: x.count,
                }),
                _ => None,
            }
        })
        .collect::<Vec<_>>();
    let tech = s.research[&b.owner]
        .levels
        .get(&ResearchId::HyperspaceTechnology)
        .copied()
        .unwrap_or_default();
    Ok(researched_payload_capacity(&stacks, r, tech)? / SCALE)
}

fn jobs(s: &GameState, b: &Body, r: &Ruleset, at: i64, level: u32) -> Result<Vec<Job>> {
    let mut next = b.clone();
    next.levels.insert(Building::NaniteFactory, level + 1);
    let stock = whole(settle_production(s, b, at, r)?.amounts);
    let mut orders = vec![];
    for ship in [
        SmallCargo,
        LargeCargo,
        SolarSatellite,
        LightFighter,
        Battleship,
        Dreadnought,
    ] {
        let item = ManufacturedItem::Ship(ship);
        let q = inspect_progression(
            s,
            Actor::Player(b.owner),
            &QuoteRequest::Manufacture {
                body: b.id,
                item,
                quantity: 1,
            },
            at,
            r,
        )?;
        if q.blockers.iter().any(|x| {
            !matches!(
                x.code,
                GameError::InsufficientResources | GameError::QueueCapacity | GameError::YardLocked
            )
        }) {
            continue;
        }
        if let (Some(old), Ok(new)) = (q.terms, manufacture_terms(&next, item, 1, r)) {
            let cost = whole(old.paid());
            orders.push(Job {
                item: format!("{ship:?}"),
                before: old.duration(),
                after: new.duration(),
                cost,
                short: shortage(cost, stock),
            });
        }
    }
    if orders.is_empty() {
        let building = if b
            .levels
            .get(&Building::RoboticsFactory)
            .copied()
            .unwrap_or_default()
            < 2
        {
            Building::RoboticsFactory
        } else {
            Building::Shipyard
        };
        if let (Ok(old), Ok(new)) = (
            building_terms(b, building, BuildingAction::Upgrade, r),
            building_terms(&next, building, BuildingAction::Upgrade, r),
        ) {
            let cost = whole(old.paid());
            orders.push(Job {
                item: format!("{building:?}"),
                before: old.duration(),
                after: new.duration(),
                cost,
                short: shortage(cost, stock),
            });
        }
    }
    Ok(orders)
}

pub(super) fn compare(s: &GameState, r: &Ruleset, now: i64) -> Result<Vec<Yard>> {
    let mut yards = vec![];
    let no_freighters = !s
        .inventories
        .iter()
        .any(|x| x.count > 0 && matches!(x.item, ManufacturedItem::Ship(SmallCargo | LargeCargo)));
    for b in s.bodies.values().filter(|b| b.kind == BodyKind::Planet) {
        let at = now.max(b.checkpoint.at);
        let level = b
            .levels
            .get(&Building::NaniteFactory)
            .copied()
            .unwrap_or_default();
        let q = inspect_progression(
            s,
            Actor::Player(b.owner),
            &QuoteRequest::Upgrade {
                body: b.id,
                building: Building::NaniteFactory,
            },
            at,
            r,
        )?;
        let fields = body_field_capacity(b, r)?
            .saturating_sub(b.levels.values().sum::<u32>())
            .saturating_sub(reserved_fields(s, b.id)?);
        let until = s
            .constructions
            .values()
            .filter(|x| x.body == b.id)
            .map(|x| x.due_at)
            .chain(
                s.manufacturing_batches
                    .values()
                    .filter(|x| x.body == b.id)
                    .map(|x| x.final_due_at),
            )
            .max();
        let jobs = jobs(s, b, r, at, level)?;
        let ready = until.is_none()
            && fields > 0
            && q.terms.is_some()
            && q.blockers.iter().all(|x| {
                matches!(
                    x.code,
                    GameError::InsufficientResources | GameError::PrerequisiteMissing
                )
            });
        let value = q.terms.map(|t| whole(t.paid())).unwrap_or_default();
        let aid = if no_freighters {
            jobs.first().map(|j| j.short).unwrap_or_default()
        } else {
            Resources::default()
        };
        let quote = derived_id(
            InputId(b.id.0),
            &hash(&(
                b.revision,
                level,
                fields,
                &r.hash,
                s.research[&b.owner].revision,
                no_freighters,
            ))
            .0,
        );
        yards.push((
            b.coordinates,
            Yard {
                planet: b.id.0,
                name: b.name.clone().unwrap_or_else(|| "Planet".into()),
                coordinates: world_edit::coordinate_label(b.coordinates),
                freight: freight(s, b, r)?,
                quote,
                level,
                fields,
                until,
                ready,
                jobs,
                aid,
                value,
            },
        ));
    }
    yards.sort_by_key(|(c, _)| *c);
    Ok(yards.into_iter().map(|(_, y)| y).collect())
}
