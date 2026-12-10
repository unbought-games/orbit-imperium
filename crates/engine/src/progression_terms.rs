//! Immutable progression formulas. Rates, costs and durations never use floating point.
use crate::numeric::*;
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgressionRules {
    /// Per completed Plasma level, in metal/crystal/deuterium order. Absent in retained universes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plasma_mine_bonus_bps: Option<[u16; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fusion_reactor: Option<FusionRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solar_satellite: Option<SolarSatelliteRule>,
    pub building_formula: String,
    pub demolition_formula: String,
    /// Whole resource units, certified by G03; scaled only on use.
    pub storage_capacities: Vec<i64>,
    pub research: BTreeMap<ResearchId, BuildingRule>,
    pub unit_costs: Vec<UnitCost>,
    pub max_active_manufacturing_entries: usize,
    /// Total levels in each body construction queue and in each empire research queue.
    #[serde(
        default = "default_development_queue_depth",
        skip_serializing_if = "is_default_queue_depth"
    )]
    pub development_queue_depth: usize,
}
pub const MAX_DEVELOPMENT_QUEUE_DEPTH: usize = 256;
pub const fn default_development_queue_depth() -> usize {
    3
}
fn is_default_queue_depth(value: &usize) -> bool {
    *value == default_development_queue_depth()
}
pub const ION_DEMOLITION_FORMULA: &str = "DemolitionIon";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitCost {
    pub item: ManufacturedItem,
    pub cost: Resources,
}
impl ProgressionRules {
    pub fn ion_demolition(&self) -> bool {
        self.demolition_formula == ION_DEMOLITION_FORMULA
    }

    pub(crate) fn validate(&self, a: &RulesArtifact) -> Result<(), RulesError> {
        if self.plasma_mine_bonus_bps.is_some()
            && !self.research.contains_key(&ResearchId::PlasmaTechnology)
        {
            return Err(RulesError::InvalidReference);
        }
        if self.building_formula != "BuildingRedesign2011"
            || (self.demolition_formula != "DemolitionClassic"
                && !(self.ion_demolition()
                    && self.research.contains_key(&ResearchId::IonTechnology)))
            || self.max_active_manufacturing_entries != 256
            || !(1..=MAX_DEVELOPMENT_QUEUE_DEPTH).contains(&self.development_queue_depth)
            || self.storage_capacities.len() != 34
            || self.storage_capacities[0] != 10000
            || !self.storage_capacities.windows(2).all(|p| p[0] < p[1])
            || self
                .storage_capacities
                .iter()
                .any(|n| *n < 0 || n.checked_mul(SCALE).is_none())
        {
            return Err(RulesError::InvalidReference);
        }
        if Building::MVP.iter().any(|k| !a.buildings.contains_key(k))
            || ResearchId::MVP
                .iter()
                .any(|k| !self.research.contains_key(k))
        {
            return Err(RulesError::InvalidReference);
        }
        for (&k, r) in &self.research {
            if !ResearchId::MVP.contains(&k)
                && !matches!(
                    k,
                    ResearchId::ImpulseDrive
                        | ResearchId::LaserTechnology
                        | ResearchId::IonTechnology
                        | ResearchId::PlasmaTechnology
                        | ResearchId::HyperspaceTechnology
                        | ResearchId::HyperspaceDrive
                        | ResearchId::Astrophysics
                        | ResearchId::IntergalacticResearchNetwork
                        | ResearchId::GravitonTechnology
                )
            {
                return Err(RulesError::InvalidReference);
            }
            let growth = match k {
                ResearchId::Astrophysics => [7, 4],
                ResearchId::GravitonTechnology if r.base == [0; 3] => [GRAVITON_ENERGY_GROWTH, 1],
                ResearchId::GravitonTechnology => return Err(RulesError::Range),
                _ => [2, 1],
            };
            if r.base.iter().any(|v| *v < 0) || r.growth != growth {
                return Err(RulesError::Range);
            }
        }
        if a.buildings.contains_key(&Building::FusionReactor) != self.fusion_reactor.is_some() {
            return Err(RulesError::InvalidReference);
        }
        if let Some(rule) = &self.fusion_reactor {
            // The selected no-self-start equilibrium assumes no background fuel.
            // Refuse incompatible custom economies instead of inventing cycling.
            if a.base_income[2] != 0 {
                return Err(RulesError::InvalidReference);
            }
            rule.validate()?;
        }
        if let Some(rule) = &self.solar_satellite {
            rule.validate()?;
            if a.world.is_none()
                || a.ships.contains_key(&ShipType::SolarSatellite)
                || !a
                    .catalog
                    .iter()
                    .any(|e| e.key == CatalogKey::Ship(ShipType::SolarSatellite) && !e.mobile)
                || !self
                    .unit_costs
                    .iter()
                    .any(|u| u.item == ManufacturedItem::Ship(ShipType::SolarSatellite))
            {
                return Err(RulesError::InvalidReference);
            }
        }
        let mut items = BTreeSet::new();
        for u in &self.unit_costs {
            if !items.insert(u.item)
                || u.cost
                    .values()
                    .iter()
                    .any(|v| *v < 0 || v.checked_mul(SCALE).is_none())
            {
                return Err(RulesError::Range);
            }
        }
        for ship in a.ships.keys() {
            if !matches!(
                ship,
                ShipType::SmallCargo
                    | ShipType::ColonyShip
                    | ShipType::LargeCargo
                    | ShipType::LightFighter
                    | ShipType::HeavyFighter
                    | ShipType::Cruiser
                    | ShipType::Bomber
                    | ShipType::Battlecruiser
                    | ShipType::Battleship
                    | ShipType::Destroyer
                    | ShipType::Dreadnought
                    | ShipType::Recycler
                    | ShipType::EspionageProbe
            ) {
                return Err(RulesError::InvalidReference);
            }
            if !items.contains(&ManufacturedItem::Ship(*ship)) {
                return Err(RulesError::InvalidReference);
            }
        }
        for unit in &self.unit_costs {
            if !a.catalog.iter().any(|e| e.key == unit.item.catalog_key())
                || match unit.item {
                    ManufacturedItem::Ship(ShipType::SolarSatellite) => {
                        self.solar_satellite.is_none()
                    }
                    ManufacturedItem::Ship(k) => a.world.is_some() && !a.ships.contains_key(&k),
                    ManufacturedItem::Defense(k) => !matches!(
                        k,
                        DefenseId::RocketLauncher
                            | DefenseId::SmallShieldDome
                            | DefenseId::LargeShieldDome
                            | DefenseId::LightLaser
                            | DefenseId::HeavyLaser
                            | DefenseId::GaussCannon
                            | DefenseId::IonCannon
                            | DefenseId::PlasmaTurret
                    ),
                    ManufacturedItem::Missile(_) => {
                        a.world.as_ref().is_none_or(|w| w.missiles.is_none())
                    }
                }
            {
                return Err(RulesError::InvalidReference);
            }
        }
        Ok(())
    }
}
impl ManufacturedItem {
    pub fn catalog_key(self) -> CatalogKey {
        match self {
            Self::Ship(s) => CatalogKey::Ship(s),
            Self::Defense(d) => CatalogKey::Defense(d),
            Self::Missile(m) => CatalogKey::Missile(m),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildingAction {
    Upgrade,
    Demolition,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FacilityTerm {
    pub building: Building,
    pub level: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabTerm {
    pub body: BodyId,
    pub level: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum ProgressionMaterial {
    Transport {
        legacy: RetainedTransportMaterial,
    },
    Building {
        profile_hash: Hash,
        body: BodyId,
        building: Building,
        action: BuildingAction,
        source_level: u32,
        target_level: u32,
        #[serde(with = "resource_wire")]
        paid: Resources,
        duration_ms: i64,
        formula: String,
        facilities: Vec<FacilityTerm>,
        #[serde(with = "decimal_wire")]
        required_energy: i64,
        reserve_fields: u32,
    },
    Research {
        profile_hash: Hash,
        host: BodyId,
        research: ResearchId,
        source_level: u32,
        target_level: u32,
        #[serde(with = "resource_wire")]
        paid: Resources,
        duration_ms: i64,
        formula: String,
        labs: Vec<LabTerm>,
        #[serde(with = "decimal_wire")]
        effective_lab: i64,
        #[serde(with = "decimal_wire")]
        required_energy: i64,
    },
    Manufacture {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        silo_slots: Option<i64>,
        profile_hash: Hash,
        body: BodyId,
        item: ManufacturedItem,
        #[serde(with = "decimal_wire")]
        quantity: i64,
        #[serde(with = "resource_wire")]
        unit_cost: Resources,
        #[serde(with = "resource_wire")]
        paid: Resources,
        unit_duration_ms: i64,
        formula: String,
        facilities: Vec<FacilityTerm>,
    },
}
/// Reserved protocol-3 shape. The expanded profile never quotes transport until G07 is integrated.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetainedTransportMaterial {
    #[serde(with = "decimal_wire")]
    pub fuel: i64,
    #[serde(with = "decimal_wire")]
    pub capacity: i64,
    #[serde(with = "decimal_wire")]
    pub maximum_payload: i64,
    pub profile_hash: Hash,
    #[serde(with = "resource_wire")]
    pub cost: Resources,
    pub duration: i64,
    pub target_level: Option<u32>,
}
impl ProgressionMaterial {
    pub fn paid(&self) -> Resources {
        match self {
            Self::Transport { legacy } => legacy.cost,
            Self::Building { paid, .. }
            | Self::Research { paid, .. }
            | Self::Manufacture { paid, .. } => *paid,
        }
    }
    pub fn duration(&self) -> i64 {
        match self {
            Self::Transport { legacy } => legacy.duration,
            Self::Building { duration_ms, .. } | Self::Research { duration_ms, .. } => *duration_ms,
            Self::Manufacture {
                unit_duration_ms, ..
            } => *unit_duration_ms,
        }
    }
}
pub mod decimal_wire {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(n: &i64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&n.to_string())
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<i64, D::Error> {
        let s = String::deserialize(d)?;
        if s.is_empty()
            || s.len() > 19
            || !s.bytes().all(|b| b.is_ascii_digit())
            || (s.len() > 1 && s.starts_with('0'))
        {
            return Err(serde::de::Error::custom(
                "canonical nonnegative decimal required",
            ));
        }
        s.parse().map_err(serde::de::Error::custom)
    }
}
pub mod resource_wire {
    use super::*;
    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Wire {
        #[serde(with = "decimal_wire")]
        metal: i64,
        #[serde(with = "decimal_wire")]
        crystal: i64,
        #[serde(with = "decimal_wire")]
        deuterium: i64,
    }
    pub fn serialize<S: serde::Serializer>(v: &Resources, s: S) -> Result<S::Ok, S::Error> {
        Wire {
            metal: v.metal,
            crystal: v.crystal,
            deuterium: v.deuterium,
        }
        .serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Resources, D::Error> {
        let v = Wire::deserialize(d)?;
        Ok(Resources {
            metal: v.metal,
            crystal: v.crystal,
            deuterium: v.deuterium,
        })
    }
}
fn enabled(r: &Ruleset, key: CatalogKey) -> Result<(), GameError> {
    if !r.progression() || !r.artifact.catalog.iter().any(|e| e.key == key && e.enabled) {
        Err(GameError::UnavailableContent)
    } else {
        Ok(())
    }
}
fn level(b: &Body, k: Building) -> Result<u32, GameError> {
    b.levels.get(&k).copied().ok_or(GameError::InvalidInput)
}
// Older artifacts do not define Nanite. A supported building must have an
// explicit completed level; missing live facts must not silently become zero.
fn nanite_level(body: &Body, rules: &Ruleset) -> Result<u32, GameError> {
    if rules
        .artifact
        .buildings
        .contains_key(&Building::NaniteFactory)
    {
        level(body, Building::NaniteFactory)
    } else {
        Ok(0)
    }
}
fn paid(raw: &[Rational; 3]) -> Result<Resources, GameError> {
    let mut out = [0; 3];
    for i in 0..3 {
        out[i] = floor(raw[i].clone())?
            .checked_mul(SCALE)
            .ok_or(GameError::NumericRange)?;
    }
    Ok(Resources::from_values(out))
}
fn millis(seconds: i64) -> Result<i64, GameError> {
    let d = seconds
        .max(1)
        .checked_mul(1000)
        .ok_or(GameError::NumericRange)?;
    if d > MAX_WIRE_MS {
        return Err(GameError::NumericRange);
    }
    Ok(d)
}
pub fn storage_capacity(level: u32, rules: &Ruleset) -> Result<i64, GameError> {
    rules
        .artifact
        .progression
        .as_ref()
        .ok_or(GameError::UnavailableContent)?
        .storage_capacities
        .get(level as usize)
        .and_then(|n| n.checked_mul(SCALE))
        .ok_or(GameError::NumericRange)
}
/// Price a building order using the owner's completed research and the saved formula.
pub fn building_order_terms(
    body: &Body,
    building: Building,
    action: BuildingAction,
    levels: &ResearchLevels,
    rules: &Ruleset,
) -> Result<ProgressionMaterial, GameError> {
    let mut terms = building_terms(body, building, action, rules)?;
    if let ProgressionMaterial::Building {
        action: BuildingAction::Demolition,
        formula,
        paid,
        ..
    } = &mut terms
        && formula == ION_DEMOLITION_FORMULA
    {
        let ion = levels
            .levels
            .get(&ResearchId::IonTechnology)
            .ok_or(GameError::InvalidInput)?;
        let percent = 100 - 4 * i64::from((*ion).min(25));
        // Start with the normal whole-unit charge and floor each payable resource.
        // Dividing out SCALE first leaves room for the percentage multiplication.
        *paid = Resources::from_values(
            paid.values()
                .map(|micro| micro / SCALE * percent / 100 * SCALE),
        );
    }
    Ok(terms)
}

/// Baseline formula at Ion level zero. Gameplay demolition uses `building_order_terms`.
pub fn building_terms(
    body: &Body,
    building: Building,
    action: BuildingAction,
    rules: &Ruleset,
) -> Result<ProgressionMaterial, GameError> {
    enabled(rules, CatalogKey::Building(building))?;
    if matches!(building, Building::Terraformer | Building::LunarBase)
        && action == BuildingAction::Demolition
    {
        return Err(GameError::NotDemolishable);
    }
    let source = level(body, building)?;
    let target = match action {
        BuildingAction::Upgrade => source.checked_add(1).ok_or(GameError::NumericRange)?,
        BuildingAction::Demolition => source.checked_sub(1).ok_or(GameError::InvalidInput)?,
    };
    let mut future = body.clone();
    future.levels.insert(building, target);
    body_field_capacity(&future, rules)?;
    production_rates(&future, rules)?;
    energy_stats(&future, rules)?;
    if matches!(
        building,
        Building::MetalStorage | Building::CrystalStorage | Building::DeuteriumTank
    ) {
        storage_capacity(target, rules)?;
    }
    let r = rules
        .artifact
        .buildings
        .get(&building)
        .ok_or(GameError::UnavailableContent)?;
    let raw = if target == 0 {
        let inverse = ratio(r.growth[1], r.growth[0])?;
        std::array::from_fn(|i| integer(r.base[i]) * inverse.clone())
    } else {
        level_cost(r, target)?
    };
    let robotics = level(body, Building::RoboticsFactory)?;
    let nanite = nanite_level(body, rules)?;
    let b = floor(
        integer(3600) * (raw[0].clone() + raw[1].clone())
            / integer(2500)
            / integer(1 + i64::from(robotics))
            / power(integer(2), nanite)?
            / integer(i64::from(rules.speed)),
    )?;
    let seconds = if action == BuildingAction::Upgrade && b >= 100 {
        b - 90
    } else {
        b.max(1)
    };
    let progression = rules
        .artifact
        .progression
        .as_ref()
        .ok_or(GameError::UnavailableContent)?;
    Ok(ProgressionMaterial::Building {
        profile_hash: rules.hash.clone(),
        body: body.id,
        building,
        action,
        source_level: source,
        target_level: target,
        paid: paid(&raw)?,
        duration_ms: millis(seconds)?,
        formula: match action {
            BuildingAction::Upgrade => progression.building_formula.clone(),
            BuildingAction::Demolition => progression.demolition_formula.clone(),
        },
        facilities: vec![
            FacilityTerm {
                building: Building::NaniteFactory,
                level: nanite,
            },
            FacilityTerm {
                building: Building::RoboticsFactory,
                level: robotics,
            },
        ],
        required_energy: if building == Building::Terraformer {
            terraformer_required_energy(target)?
        } else {
            0
        },
        reserve_fields: u32::from(action == BuildingAction::Upgrade),
    })
}
// Round each raw base-derived cost independently to the nearest 100, ties up.
// Never feed an earlier level's rounded payment into the next level.
fn astrophysics_payment(raw: &[Rational; 3]) -> Result<Resources, GameError> {
    let mut values = [0; 3];
    for (i, value) in raw.iter().enumerate() {
        values[i] = floor(value.clone() / integer(100) + ratio(1, 2)?)?
            .checked_mul(100 * SCALE)
            .ok_or(GameError::NumericRange)?;
    }
    Ok(Resources::from_values(values))
}

/// Price an owned asset even when its catalog entry is disabled for new orders.
pub fn catalog_asset_value(
    rules: &Ruleset,
    item: CatalogKey,
    level: Option<u32>,
) -> Result<i64, GameError> {
    let progression = rules
        .artifact
        .progression
        .as_ref()
        .ok_or(GameError::UnavailableContent)?;
    let cost = match (item, level) {
        (CatalogKey::Building(building), Some(level)) => {
            let terms = rules
                .artifact
                .buildings
                .get(&building)
                .ok_or(GameError::UnavailableContent)?;
            paid(&level_cost(terms, level)?)?
        }
        (CatalogKey::Research(research), Some(level)) => {
            research_level_payment(progression, research, level)?
        }
        (_, None) => {
            let cost = progression
                .unit_costs
                .iter()
                .find(|u| u.item.catalog_key() == item)
                .ok_or(GameError::UnavailableContent)?
                .cost;
            return cost
                .values()
                .into_iter()
                .try_fold(0i64, add)?
                .checked_mul(SCALE)
                .ok_or(GameError::NumericRange);
        }
        _ => return Err(GameError::InvalidInput),
    };
    cost.values().into_iter().try_fold(0i64, add)
}
fn level_cost(terms: &BuildingRule, level: u32) -> Result<[Rational; 3], GameError> {
    let source = level.checked_sub(1).ok_or(GameError::InvalidInput)?;
    let growth = power(ratio(terms.growth[0], terms.growth[1])?, source)?;
    Ok(std::array::from_fn(|i| {
        integer(terms.base[i]) * growth.clone()
    }))
}
fn research_level_payment(
    progression: &ProgressionRules,
    research: ResearchId,
    level: u32,
) -> Result<Resources, GameError> {
    let terms = progression
        .research
        .get(&research)
        .ok_or(GameError::UnavailableContent)?;
    let raw = level_cost(terms, level)?;
    if research == ResearchId::Astrophysics {
        astrophysics_payment(&raw)
    } else {
        paid(&raw)
    }
}

/// The payment depends only on completed research and the saved rules, never labs.
pub fn research_payment(
    levels: &ResearchLevels,
    research: ResearchId,
    rules: &Ruleset,
) -> Result<Resources, GameError> {
    Ok(research_requirements(levels, research, rules)?.0)
}

fn research_requirements(
    levels: &ResearchLevels,
    research: ResearchId,
    rules: &Ruleset,
) -> Result<(Resources, i64), GameError> {
    enabled(rules, CatalogKey::Research(research))?;
    let source = *levels
        .levels
        .get(&research)
        .ok_or(GameError::InvalidInput)?;
    source.checked_add(1).ok_or(GameError::NumericRange)?;
    if research == ResearchId::GravitonTechnology {
        return Ok((Resources::default(), graviton_required_energy(source)?));
    }
    let progression = rules
        .artifact
        .progression
        .as_ref()
        .ok_or(GameError::UnavailableContent)?;
    Ok((
        research_level_payment(progression, research, source + 1)?,
        0,
    ))
}

/// Single-lab formula primitive for legacy formula fixtures. Gameplay must select
/// the complete network with `research_labs` and use `research_terms_with_labs`.
pub fn research_terms(
    body: &Body,
    levels: &ResearchLevels,
    research: ResearchId,
    rules: &Ruleset,
) -> Result<ProgressionMaterial, GameError> {
    research_terms_with_labs(
        body,
        levels,
        research,
        rules,
        vec![LabTerm {
            body: body.id,
            level: level(body, Building::ResearchLab)?,
        }],
    )
}

pub fn research_terms_with_labs(
    body: &Body,
    levels: &ResearchLevels,
    research: ResearchId,
    rules: &Ruleset,
    labs: Vec<LabTerm>,
) -> Result<ProgressionMaterial, GameError> {
    let (cost, required_energy) = research_requirements(levels, research, rules)?;
    let source = levels.levels[&research];
    let target = source.checked_add(1).ok_or(GameError::NumericRange)?;
    let effective_lab = labs
        .iter()
        .try_fold(0i64, |sum, lab| sum.checked_add(i64::from(lab.level)))
        .ok_or(GameError::NumericRange)?;
    let denominator = effective_lab
        .checked_add(1)
        .ok_or(GameError::NumericRange)?;
    let seconds = floor(
        integer(3600) * integer(add(cost.metal / SCALE, cost.crystal / SCALE)?)
            / integer(1000)
            / integer(denominator)
            / integer(i64::from(rules.speed)),
    )?;
    Ok(ProgressionMaterial::Research {
        profile_hash: rules.hash.clone(),
        host: body.id,
        research,
        source_level: source,
        target_level: target,
        paid: cost,
        duration_ms: millis(seconds)?,
        formula: if research == ResearchId::Astrophysics {
            "ResearchAstrophysics"
        } else {
            "ResearchClassic"
        }
        .into(),
        labs,
        effective_lab,
        required_energy,
    })
}
pub fn manufacture_terms(
    body: &Body,
    item: ManufacturedItem,
    quantity: i64,
    rules: &Ruleset,
) -> Result<ProgressionMaterial, GameError> {
    enabled(rules, item.catalog_key())?;
    if quantity <= 0 {
        return Err(GameError::InvalidInput);
    }
    let p = rules
        .artifact
        .progression
        .as_ref()
        .ok_or(GameError::UnavailableContent)?;
    let raw = p
        .unit_costs
        .iter()
        .find(|u| u.item == item)
        .ok_or(GameError::UnavailableContent)?
        .cost;
    let mut unit = [0; 3];
    let mut total = [0; 3];
    for i in 0..3 {
        unit[i] = raw.values()[i]
            .checked_mul(SCALE)
            .ok_or(GameError::NumericRange)?;
        total[i] = unit[i]
            .checked_mul(quantity)
            .ok_or(GameError::NumericRange)?;
    }
    let yard = level(body, Building::Shipyard)?;
    let nanite = nanite_level(body, rules)?;
    let duration = millis(floor(
        integer(3600) * integer(add(raw.metal, raw.crystal)?)
            / integer(2500)
            / integer(1 + i64::from(yard))
            / power(integer(2), nanite)?
            / integer(i64::from(rules.speed)),
    )?)?;
    deadline(
        0,
        duration
            .checked_mul(quantity)
            .ok_or(GameError::NumericRange)?,
    )?;
    Ok(ProgressionMaterial::Manufacture {
        silo_slots: if let ManufacturedItem::Missile(m) = item {
            missile_rules(rules).map(|rule| rule.weight(m))
        } else {
            None
        },
        profile_hash: rules.hash.clone(),
        body: body.id,
        item,
        quantity,
        unit_cost: Resources::from_values(unit),
        paid: Resources::from_values(total),
        unit_duration_ms: duration,
        formula: "ManufactureClassic".into(),
        facilities: vec![
            FacilityTerm {
                building: Building::NaniteFactory,
                level: nanite,
            },
            FacilityTerm {
                building: Building::Shipyard,
                level: yard,
            },
        ],
    })
}
