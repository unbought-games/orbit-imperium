use crate::*;
use orbit_engine::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CommandDto3 {
    Legacy(CommandDto),
    Progression(Command),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandEnvelopeV3 {
    pub protocol: i32,
    pub binding: Binding,
    pub command_id: CommandId,
    pub command: CommandDto3,
}
impl CommandEnvelopeV3 {
    pub fn domain(&self) -> Result<CommandEnvelope, ServiceError> {
        if self.protocol != 3 {
            return Err(ServiceError::UnsupportedProtocol);
        }
        let command = match &self.command {
            CommandDto3::Legacy(c) => {
                CommandEnvelope::try_from(CommandEnvelopeDto {
                    protocol: 3,
                    epoch: self.binding.epoch,
                    command_id: self.command_id,
                    command: c.clone(),
                })?
                .command
            }
            CommandDto3::Progression(c) => {
                if matches!(c, Command::LaunchTransport { .. } | Command::World { .. }) {
                    return Err(ServiceError::Malformed);
                }
                c.clone()
            }
        };
        let expected = match &command {
            Command::StartUpgrade {
                expected_terms_hash,
                ..
            }
            | Command::StartDemolition {
                expected_terms_hash,
                ..
            }
            | Command::StartResearch {
                expected_terms_hash,
                ..
            }
            | Command::StartManufacture {
                expected_terms_hash,
                ..
            }
            | Command::LaunchTransport {
                expected_terms_hash,
                ..
            } => Some(expected_terms_hash),
            _ => None,
        };
        if expected.is_some_and(|h| {
            h.0.len() != 64
                || !h
                    .0
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        }) {
            return Err(ServiceError::Malformed);
        }
        if let Command::SetProduction { settings, .. } = &command
            && settings
                .producers()
                .into_iter()
                .chain([settings.fusion_reactor, settings.solar_satellite])
                .any(|v| v > 100 || !v.is_multiple_of(10))
        {
            return Err(ServiceError::Malformed);
        }
        Ok(CommandEnvelope {
            protocol: 3,
            epoch: self.binding.epoch,
            command_id: self.command_id,
            command,
        })
    }
    pub fn intent_hash(&self) -> Result<Hash, ServiceError> {
        Ok(hash(
            &serde_json::json!({"protocol":3,"binding":self.binding,"command_id":self.command_id,"command":canonical_command(&self.domain()?.command)}),
        ))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum QuoteRequestDto3 {
    Legacy(QuoteRequestDto),
    Progression(QuoteRequest),
}
impl QuoteRequestDto3 {
    pub fn domain(self) -> Result<QuoteRequest, ServiceError> {
        match self {
            Self::Legacy(q) => q.try_into(),
            Self::Progression(q) => {
                if matches!(q, QuoteRequest::Transport { .. }) {
                    return Err(ServiceError::Malformed);
                }
                Ok(q)
            }
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuoteQuery3 {
    pub context: QueryContext,
    pub request: QuoteRequestDto3,
}
/// One bounded collection, evaluated against a single player snapshot.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgressionOptionsBatchQuery {
    pub context: QueryContext,
    pub requests: Vec<QuoteRequestDto3>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoundProgressionOptionsBatch {
    pub options: Vec<BoundProgressionOptions>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct QuoteTerms3 {
    pub material: ProgressionMaterial,
    pub terms_hash: Hash,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoundQuote3 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_position: Option<usize>,
    pub protocol: i32,
    pub binding: Binding,
    pub request_id: uuid::Uuid,
    pub viewer_revision: String,
    pub sampled_at: i64,
    pub as_of_ms: i64,
    pub request: QuoteRequestDto3,
    pub terms: QuoteTerms3,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActiveBuildingForecast {
    pub operation: OperationId,
    #[serde(flatten)]
    pub forecast: BuildingForecast,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoundProgressionOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_forecast: Option<ActiveBuildingForecast>,
    pub protocol: i32,
    pub binding: Binding,
    pub request_id: uuid::Uuid,
    pub viewer_revision: String,
    pub sampled_at: i64,
    pub as_of_ms: i64,
    #[serde(flatten)]
    pub inspection: ProgressionInspection,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BodyV3 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jump_gate: Option<JumpGateStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moon: Option<MoonDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diameter_km: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_temperature: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silo: Option<SiloCapacity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_temperature: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colony: Option<ColonyDto>,
    pub id: BodyId,
    pub coordinates: Coordinates,
    pub kind: BodyKind,
    pub amounts: ResourceDto,
    pub capacity: ResourceDto,
    pub levels: BTreeMap<Building, u32>,
    pub fields: u32,
    pub fields_used: u32,
    pub fields_reserved: u32,
    pub energy: EnergyDto,
    pub inventories: Vec<InventoryDto>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MoonDto {
    pub parent: BodyId,
    pub created_at: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ColonyDto {
    pub diameter_km: u32,
    pub min_temperature: i32,
    pub max_temperature: i32,
    pub created_at: i64,
    pub profile: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SignedRate {
    pub sign: String,
    pub magnitude: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SatelliteProductionDto {
    pub unit_energy: String,
    pub energy_supply: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FusionProductionDto {
    pub energy_supply: String,
    pub projection_limit: Option<i64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProductionDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fusion_reactor: Option<FusionProductionDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solar_satellite: Option<SatelliteProductionDto>,
    pub body: BodyId,
    pub settings: ProductionSettings,
    pub settings_revision: String,
    pub editable: Vec<String>,
    pub gross_per_hour: ResourceDto,
    pub fuel_deuterium_per_hour: String,
    pub net_deuterium_per_hour: SignedRate,
    pub energy_supply: String,
    pub energy_demand: String,
    pub utilization: String,
    pub fuel_utilization: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlannedResearchDto {
    pub host: BodyId,
    pub research: ResearchId,
    pub target_level: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResearchOperationDto {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<PlannedResearchDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_revision: Option<String>,
    pub id: OperationId,
    pub host: BodyId,
    pub research: ResearchId,
    pub source_level: u32,
    pub target_level: u32,
    pub paid: ResourceDto,
    pub started_at: i64,
    pub due_at: i64,
    pub labs: Vec<LabTerm>,
    pub effective_lab: String,
    pub can_cancel: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ManufacturingBatchDto {
    pub id: OperationId,
    pub body: BodyId,
    pub item: ManufacturedItem,
    pub quantity: String,
    pub completed_prefix: String,
    pub remaining: String,
    pub paid: ResourceDto,
    pub accepted_at: i64,
    pub first_start_at: i64,
    pub next_due_at: i64,
    pub final_due_at: i64,
    pub unit_duration_ms: i64,
    pub state: String,
    pub can_cancel: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProgressionLimits {
    #[serde(default = "legacy_queue_depth")]
    pub development_queue_depth: usize,
    pub max_active_manufacturing_entries: usize,
}
// Older servers expose only the active building or research order.
fn legacy_queue_depth() -> usize {
    1
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProgressionView {
    pub production: Vec<ProductionDto>,
    pub research_operation: Option<ResearchOperationDto>,
    pub manufacturing: Vec<ManufacturingBatchDto>,
    pub limits: ProgressionLimits,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoundView3 {
    pub protocol: i32,
    pub binding: Binding,
    pub request_id: uuid::Uuid,
    pub viewer_revision: String,
    pub sampled_at: i64,
    pub as_of_ms: i64,
    pub profile_hash: Hash,
    pub speed: i32,
    pub catalog: Vec<crate::CatalogEntryView>,
    pub research: Vec<ResearchDto>,
    pub capabilities: Vec<CapabilityState>,
    pub bodies: Vec<BodyV3>,
    pub constructions: Vec<ConstructionDto>,
    pub fleets: Vec<FleetDto>,
    pub reports: Vec<ReportDto>,
    pub destinations: Vec<PublicDestination>,
    pub reports_truncated: bool,
    pub destinations_truncated: bool,
    pub progression: ProgressionView,
}
impl<S: GameStore> GameService<S> {
    pub async fn require_protocol(
        &self,
        account: AccountId,
        u: UniverseId,
        protocol: i32,
    ) -> Result<(), ServiceError> {
        if self.store.member_protocol(account, u).await? != protocol {
            return Err(ServiceError::UnsupportedProtocol);
        }
        Ok(())
    }
    pub async fn progression_options(
        &self,
        p: Principal,
        c: QueryContext,
        request: QuoteRequestDto3,
    ) -> Result<ReadSnapshot<BoundProgressionOptions>, ServiceError> {
        Self::principal(p, c.binding)?;
        self.store.bot_observe(c.binding).await?;
        let q = request.domain()?;
        let ReadSnapshot {
            facts: (facts, revision),
            progress,
        } = self.store.bound_quote(c.binding, &q).await?;
        if !facts.rules.progression() {
            return Err(ServiceError::UnsupportedProtocol);
        }
        Ok(ReadSnapshot {
            progress,
            facts: progression_option(&facts, revision, &c, &q)?,
        })
    }
    pub async fn progression_options_batch(
        &self,
        p: Principal,
        query: ProgressionOptionsBatchQuery,
    ) -> Result<ReadSnapshot<BoundProgressionOptionsBatch>, ServiceError> {
        let c = query.context;
        Self::principal(p, c.binding)?;
        let requests = progression_batch_requests(query.requests)?;
        self.store.bot_observe(c.binding).await?;
        // Every allowed request uses the player's progression scope. The store
        // loads all owned bodies and research, so one read serves the collection.
        let ReadSnapshot {
            facts: (facts, revision),
            progress,
        } = self.store.bound_quote(c.binding, &requests[0]).await?;
        if !facts.rules.progression() {
            return Err(ServiceError::UnsupportedProtocol);
        }
        let options = requests
            .iter()
            .map(|request| progression_option(&facts, revision, &c, request))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ReadSnapshot {
            facts: BoundProgressionOptionsBatch { options },
            progress,
        })
    }
    pub async fn progression_quote(
        &self,
        p: Principal,
        c: QueryContext,
        request: QuoteRequestDto3,
    ) -> Result<ReadSnapshot<BoundQuote3>, ServiceError> {
        let ReadSnapshot { facts: x, progress } = self.progression_options(p, c, request).await?;
        if let Some(b) = x.inspection.blockers.first() {
            return Err(ServiceError::GameRejected(b.code.clone()));
        }
        Ok(ReadSnapshot {
            progress,
            facts: BoundQuote3 {
                queue_position: x.inspection.queue_position,
                protocol: x.protocol,
                binding: x.binding,
                request_id: x.request_id,
                viewer_revision: x.viewer_revision,
                sampled_at: x.sampled_at,
                as_of_ms: x.as_of_ms,
                request: QuoteRequestDto3::Progression(x.inspection.request),
                terms: QuoteTerms3 {
                    material: x.inspection.terms.ok_or(ServiceError::InvariantFailure)?,
                    terms_hash: x
                        .inspection
                        .terms_hash
                        .ok_or(ServiceError::InvariantFailure)?,
                },
            },
        })
    }
    pub async fn progression_submit(
        &self,
        p: Principal,
        e: CommandEnvelopeV3,
    ) -> Result<BoundReceipt, ServiceError> {
        Self::principal(p, e.binding)?;
        e.domain()?;
        Ok(self.store.bound_admit3(e).await?)
    }
    pub async fn progression_view(
        &self,
        p: Principal,
        c: QueryContext,
    ) -> Result<ReadSnapshot<BoundView3>, ServiceError> {
        let facts = self.read_viewer_snapshot(p, c.binding).await?;
        if !facts.rules.progression() {
            return Err(ServiceError::UnsupportedProtocol);
        }
        facts.try_map(|facts| progression_projection(&facts, c))
    }
}

pub(crate) fn progression_projection(
    facts: &ViewerSnapshot,
    c: QueryContext,
) -> Result<BoundView3, ServiceError> {
    let s = facts
        .progression
        .as_ref()
        .or(facts.world.as_ref())
        .ok_or(ServiceError::InvariantFailure)?;
    let limits = facts
        .rules
        .artifact
        .progression
        .as_ref()
        .ok_or(ServiceError::InvariantFailure)?;
    let projection = orbit_engine::project(facts, facts.at, &facts.rules)
        .map_err(|_| ServiceError::InvariantFailure)?;
    let mut bodies = vec![];
    let mut production = vec![];
    for b in &projection.bodies {
        let settings = &s.production_settings[&b.id];
        let satellites = solar_satellite_count(s, b, &facts.rules)
            .map_err(|_| ServiceError::InvariantFailure)?;
        let economy =
            body_economy(s, b, &facts.rules).map_err(|_| ServiceError::InvariantFailure)?;
        let energy = &economy.energy;
        let rate = economy.gross;
        bodies.push(BodyV3 {
            jump_gate: None,
            moon: None,
            diameter_km: facts
                .homeworld
                .as_ref()
                .filter(|(id, _)| *id == b.id && b.kind == BodyKind::Planet)
                .map(|(_, homeworld)| homeworld.diameter_km),
            min_temperature: (b.kind == BodyKind::Planet).then_some(b.max_temperature - 40),
            silo: missile_rules(&facts.rules)
                .filter(|_| b.kind == BodyKind::Planet)
                .map(|r| silo_capacity(s, b, r))
                .transpose()
                .map_err(|_| ServiceError::InvariantFailure)?,
            max_temperature: (b.kind == BodyKind::Planet).then_some(b.max_temperature),
            colony: None,
            id: b.id,
            coordinates: b.coordinates,
            kind: b.kind,
            name: b.name.clone(),
            amounts: b.checkpoint.amounts.into(),
            capacity: orbit_engine::body_storage_capacity(b, &facts.rules)
                .map_err(|_| ServiceError::InvariantFailure)?
                .into(),
            levels: b.levels.clone(),
            fields: orbit_engine::body_field_capacity(b, &facts.rules)
                .map_err(|_| ServiceError::InvariantFailure)?,
            fields_used: b
                .levels
                .values()
                .try_fold(0u32, |a, v| a.checked_add(*v))
                .ok_or(ServiceError::InvariantFailure)?,
            fields_reserved: reserved_fields(s, b.id)
                .map_err(|_| ServiceError::InvariantFailure)?,
            energy: EnergyDto {
                supply: energy.supply.to_string(),
                demand: energy.demand.to_string(),
                utilization: energy.utilization.to_string(),
            },
            inventories: projection
                .inventories
                .iter()
                .filter(|x| x.body == b.id)
                .map(|x| InventoryDto {
                    item: x.item,
                    count: x.count.to_string(),
                })
                .collect(),
        });
        let solar_satellite = solar_satellite_rule(&facts.rules)
            .map(|_| {
                Ok::<_, ServiceError>(SatelliteProductionDto {
                    unit_energy: solar_satellite_unit_energy(b, &facts.rules)
                        .map_err(|_| ServiceError::InvariantFailure)?
                        .to_string(),
                    energy_supply: solar_satellite_energy(
                        b,
                        &effective_production_settings(s, b)
                            .map_err(|_| ServiceError::InvariantFailure)?,
                        satellites,
                        &facts.rules,
                    )
                    .map_err(|_| ServiceError::InvariantFailure)?
                    .to_string(),
                })
            })
            .transpose()?;
        let satellite_editable = solar_satellite.is_some();
        production.push(ProductionDto {
            fusion_reactor: fusion_rule(&facts.rules).map(|_| FusionProductionDto {
                energy_supply: economy.fusion_supply.to_string(),
                projection_limit: economy
                    .stable_for_ms
                    .and_then(|dt| facts.at.checked_add(dt))
                    .filter(|at| *at <= MAX_WIRE_MS),
            }),
            solar_satellite,
            body: b.id,
            settings: settings.settings.clone(),
            settings_revision: settings.revision.to_string(),
            editable: [
                "metal_mine",
                "crystal_mine",
                "deuterium_synthesizer",
                "solar_plant",
            ]
            .into_iter()
            .chain(satellite_editable.then_some("solar_satellite"))
            .chain(fusion_rule(&facts.rules).map(|_| "fusion_reactor"))
            .filter(|_| b.kind == BodyKind::Planet)
            .map(str::to_owned)
            .collect(),
            gross_per_hour: rate.into(),
            fuel_deuterium_per_hour: economy.fuel.to_string(),
            net_deuterium_per_hour: SignedRate {
                sign: if economy.net_deuterium < 0 {
                    "Negative"
                } else {
                    "Nonnegative"
                }
                .into(),
                magnitude: economy.net_deuterium.unsigned_abs().to_string(),
            },
            energy_supply: energy.supply.to_string(),
            energy_demand: energy.demand.to_string(),
            utilization: energy.utilization.to_string(),
            fuel_utilization: economy.fuel_utilization.to_string(),
        });
    }
    let research_operation = s
        .research_operations
        .values()
        .find(|x| x.owner == facts.player && x.status == ResearchStatus::Active)
        .map(|x| ResearchOperationDto {
            queue_revision: (!x.waiting.is_empty()).then(|| x.revision.to_string()),
            waiting: x
                .waiting
                .iter()
                .map(|entry| PlannedResearchDto {
                    host: entry.host,
                    research: entry.research,
                    target_level: entry.target_level,
                })
                .collect(),
            id: x.id,
            host: x.host,
            research: x.research,
            source_level: x.source_level,
            target_level: x.target_level,
            paid: x.commitment.paid.into(),
            started_at: x.commitment.started_at,
            due_at: x.commitment.due_at,
            labs: x
                .labs
                .iter()
                .map(|l| LabTerm {
                    body: l.body,
                    level: l.completed_level,
                })
                .collect(),
            effective_lab: x
                .labs
                .iter()
                .map(|l| i64::from(l.completed_level))
                .sum::<i64>()
                .to_string(),
            can_cancel: facts.at < x.commitment.due_at,
        });
    let mut batches: Vec<_> = s
        .manufacturing_batches
        .values()
        .filter(|x| x.status == ManufacturingStatus::Active)
        .collect();
    batches.sort_by_key(|x| (x.body, x.queue_sequence));
    let manufacturing = batches
        .into_iter()
        .map(|x| ManufacturingBatchDto {
            id: x.id,
            body: x.body,
            item: x.item,
            quantity: x.quantity.to_string(),
            completed_prefix: x.completed_prefix.to_string(),
            remaining: (x.quantity - x.completed_prefix).to_string(),
            paid: x.commitment.paid.into(),
            accepted_at: x.commitment.accepted_at,
            first_start_at: x.first_start_at,
            next_due_at: x.next_due_at,
            final_due_at: x.final_due_at,
            unit_duration_ms: x.unit_duration_ms,
            state: if facts.at < x.first_start_at {
                "PaidQueued"
            } else {
                "Producing"
            }
            .into(),
            can_cancel: false,
        })
        .collect();
    Ok(BoundView3 {
        protocol: facts.rules.protocol(),
        binding: c.binding,
        request_id: c.request_id,
        viewer_revision: facts.revision.to_string(),
        sampled_at: facts.at,
        as_of_ms: facts.at,
        profile_hash: facts.rules.hash.clone(),
        speed: facts.rules.speed,
        catalog: crate::catalog_view(&facts.rules)?,
        research: projection
            .research
            .levels
            .into_iter()
            .map(|(research, level)| ResearchDto { research, level })
            .collect(),
        capabilities: [
            ("Construction", true),
            ("Production", true),
            ("Demolition", true),
            ("Research", true),
            ("Manufacturing", true),
            ("Transport", false),
        ]
        .into_iter()
        .map(|(capability, enabled)| CapabilityState {
            capability: capability.into(),
            enabled,
            reason: if enabled {
                "Available"
            } else {
                "UnavailableContent"
            }
            .into(),
        })
        .collect(),
        bodies,
        constructions: projection
            .constructions
            .into_iter()
            .map(|x| ConstructionDto {
                queue_revision: (!x.waiting.is_empty()).then(|| x.revision.to_string()),
                waiting: x.waiting.into_iter().map(Into::into).collect(),
                id: x.id.to_string(),
                body: x.body,
                building: x.building,
                target_level: x.target_level,
                started_at: x.started_at,
                due_at: x.due_at,
                paid: x.paid.into(),
            })
            .collect(),
        fleets: vec![],
        reports: vec![],
        destinations: vec![],
        reports_truncated: false,
        destinations_truncated: false,
        progression: ProgressionView {
            production,
            research_operation,
            manufacturing,
            limits: ProgressionLimits {
                max_active_manufacturing_entries: limits.max_active_manufacturing_entries,
                development_queue_depth: limits.development_queue_depth,
            },
        },
    })
}

pub fn progression_batch_requests(
    requests: Vec<QuoteRequestDto3>,
) -> Result<Vec<QuoteRequest>, ServiceError> {
    if requests.is_empty() || requests.len() > 128 {
        return Err(ServiceError::Malformed);
    }
    requests
        .into_iter()
        .map(|request| {
            let request = request.domain()?;
            if !matches!(
                request,
                QuoteRequest::Upgrade { .. }
                    | QuoteRequest::Demolition { .. }
                    | QuoteRequest::Research { .. }
                    | QuoteRequest::Manufacture { .. }
            ) {
                return Err(ServiceError::Malformed);
            }
            Ok(request)
        })
        .collect()
}

// A queue quote describes a future level. The active order's forecast uses
// completed levels on the same snapshot, including the actual upgrade direction.
fn active_building_forecast(
    facts: &QuoteSnapshot,
    request: &QuoteRequest,
) -> Result<Option<ActiveBuildingForecast>, ServiceError> {
    let (QuoteRequest::Upgrade { body, building } | QuoteRequest::Demolition { body, building }) =
        request
    else {
        return Ok(None);
    };
    let Some(active) = facts.state.constructions.values().find(|op| {
        op.body == *body && op.building == *building && op.status == ConstructionStatus::Active
    }) else {
        return Ok(None);
    };
    let Some(ProgressionMaterial::Building {
        source_level,
        target_level,
        ..
    }) = &active.progression
    else {
        return Ok(None);
    };
    let colony = facts.state.bodies.get(body).ok_or(ServiceError::NotFound)?;
    let forecast = building_forecast(
        &facts.state,
        colony,
        *building,
        *source_level,
        *target_level,
        facts.at,
        &facts.rules,
    )
    .map_err(|_| ServiceError::InvariantFailure)?;
    Ok(Some(ActiveBuildingForecast {
        operation: active.id,
        forecast,
    }))
}

fn progression_option(
    facts: &QuoteSnapshot,
    revision: i64,
    c: &QueryContext,
    q: &QuoteRequest,
) -> Result<BoundProgressionOptions, ServiceError> {
    // The single-item store read checks the first subject. Bulk entries share
    // that snapshot, so enforce the same ownership gate for every other subject
    // before the engine's coverage checks (which are internal invariants).
    let body = match q {
        QuoteRequest::Upgrade { body, .. }
        | QuoteRequest::Demolition { body, .. }
        | QuoteRequest::Manufacture { body, .. } => Some(*body),
        QuoteRequest::Research { host, .. } => Some(*host),
        _ => None,
    };
    if body.is_some_and(|body| {
        !facts
            .state
            .bodies
            .get(&body)
            .is_some_and(|body| body.owner == c.binding.player)
    }) {
        return Err(ServiceError::NotFound);
    }
    let inspection = inspect_development_order(
        &facts.state,
        Actor::Player(c.binding.player),
        q,
        facts.at,
        &facts.rules,
    )
    .map_err(|_| ServiceError::InvariantFailure)?;
    if inspection
        .blockers
        .iter()
        .any(|x| matches!(x.code, GameError::NotFound | GameError::NotOwned))
    {
        return Err(ServiceError::NotFound);
    }
    Ok(BoundProgressionOptions {
        active_forecast: active_building_forecast(facts, q)?,
        protocol: facts.rules.protocol(),
        binding: c.binding,
        request_id: c.request_id,
        viewer_revision: revision.to_string(),
        sampled_at: facts.at,
        as_of_ms: facts.at,
        inspection,
    })
}

#[cfg(test)]
mod contract_tests {
    use super::*;
    #[test]
    fn progression_transport_cannot_fall_back_to_numeric_legacy_wire() {
        let request = serde_json::json!({"type":"Transport","origin":uuid::Uuid::nil(),"target":uuid::Uuid::nil(),"ships":[],"cargo":{"metal":0,"crystal":0,"deuterium":0},"speed_percent":100});
        let dto: QuoteRequestDto3 = serde_json::from_value(request).unwrap();
        assert!(matches!(dto.domain(), Err(ServiceError::Malformed)));
    }
    #[test]
    fn queue_trimming_round_trips_exact_revision_strings() {
        let command = serde_json::json!({
            "type": "TrimDevelopmentQueue",
            "operation": uuid::Uuid::nil(),
            "keep_waiting": 1,
            "expected_revision": "9007199254740993"
        });
        let decoded: CommandDto3 = serde_json::from_value(command.clone()).unwrap();
        assert_eq!(serde_json::to_value(decoded).unwrap(), command);
        let mut numeric = command;
        numeric["expected_revision"] = serde_json::json!(9007199254740993_i64);
        assert!(serde_json::from_value::<CommandDto3>(numeric).is_err());
    }
    #[test]
    fn version_three_requires_exact_complete_settings_and_revision_strings() {
        let command = serde_json::json!({"type":"SetProduction","body":uuid::Uuid::nil(),"settings":{"metal_mine":50,"crystal_mine":100,"deuterium_synthesizer":100,"solar_plant":100,"fusion_reactor":100,"solar_satellite":100},"expected_settings_revision":"0"});
        assert!(serde_json::from_value::<CommandDto3>(command.clone()).is_ok());
        let mut missing = command.clone();
        missing["settings"]
            .as_object_mut()
            .unwrap()
            .remove("fusion_reactor");
        assert!(serde_json::from_value::<CommandDto3>(missing).is_err());
        let mut numeric = command;
        numeric["expected_settings_revision"] = serde_json::json!(0);
        assert!(serde_json::from_value::<CommandDto3>(numeric).is_err());
    }
}
