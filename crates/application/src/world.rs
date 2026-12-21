mod body_order;
mod projection;
mod public_players;
use crate::*;
use orbit_engine::*;
pub use public_players::PublicPlayerNames;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandEnvelopeV4 {
    pub protocol: i32,
    pub binding: Binding,
    pub command_id: CommandId,
    pub command: CommandDto3,
}
impl CommandEnvelopeV4 {
    pub fn domain(&self) -> Result<Command, ServiceError> {
        if self.protocol != 4 {
            return Err(ServiceError::UnsupportedProtocol);
        }
        match &self.command {
            CommandDto3::Progression(Command::World { action }) => Ok(Command::World {
                action: action.clone(),
            }),
            _ => Ok(CommandEnvelopeV3 {
                protocol: 3,
                binding: self.binding,
                command_id: self.command_id,
                command: self.command.clone(),
            }
            .domain()?
            .command),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForegroundAction {
    pub presence: CommandEnvelopeV4,
    pub gameplay: CommandEnvelopeV4,
}
impl ForegroundAction {
    pub fn requires_recent_authentication(&self) -> Result<bool, ServiceError> {
        Ok(matches!(
            self.gameplay.domain()?,
            Command::World {
                action: WorldAction::RequestEmpireDeletion | WorldAction::CancelEmpireDeletion
            }
        ))
    }
    pub fn validate(&self) -> Result<(Command, Command), ServiceError> {
        if self.presence.binding != self.gameplay.binding
            || self.presence.command_id == self.gameplay.command_id
        {
            return Err(ServiceError::Malformed);
        }
        let p = self.presence.domain()?;
        let g = self.gameplay.domain()?;
        if !matches!(&p,Command::World{action:WorldAction::RecordForegroundPresence{cause:PresenceCause::GameplayGesture,paired_command_id:Some(id),..}} if *id==self.gameplay.command_id)
            || matches!(
                g,
                Command::World {
                    action: WorldAction::RecordForegroundPresence { .. }
                } | Command::LaunchTransport { .. }
                    | Command::RecallFleet { .. }
            )
        {
            return Err(ServiceError::Malformed);
        }
        Ok((p, g))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoundWorld<T> {
    pub protocol: i32,
    pub binding: Binding,
    pub request_id: uuid::Uuid,
    pub viewer_revision: String,
    pub sampled_at: i64,
    pub as_of_ms: i64,
    pub data: T,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OwnMission {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_group: Option<OperationId>,
    pub id: FleetId,
    pub intent: FleetIntent,
    pub origin: Coordinates,
    pub destination: Coordinates,
    pub leg: MissionLeg,
    pub ships: Vec<PublicShipStack>,
    pub cargo: ResourceDto,
    pub due_at: i64,
    pub launched_at: i64,
    pub duration_ms: i64,
    pub paid_fuel: String,
    pub can_recall: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MissileFlightView {
    pub id: OperationId,
    pub attacker: PlayerId,
    pub origin: Coordinates,
    pub target: Coordinates,
    pub target_body: BodyId,
    pub target_kind: BodyKind,
    pub count: String,
    pub arrival_at: i64,
    pub outgoing: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IncomingMission {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_group: Option<OperationId>,
    pub sender: PlayerId,
    pub origin: Coordinates,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_body: Option<BodyId>,
    pub target: BodyId,
    pub mission: Mission,
    pub arrival_at: i64,
    pub ships: IncomingShips,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MissionView {
    pub fleets: Vec<OwnMission>,
    pub incoming: Vec<IncomingMission>,
    pub score_value_micro: String,
    pub fleet_slots: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeldFleetView {
    pub id: FleetId,
    pub owner: PlayerId,
    pub target: BodyId,
    pub ships: Vec<PublicShipStack>,
    pub departure_at: Timestamp,
    pub can_supply: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DepotView {
    pub body: BodyId,
    pub remaining_budget: String,
    pub next_budget_release_at: Option<Timestamp>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AttackGroupMemberView {
    pub owner: PlayerId,
    pub ships: Vec<PublicShipStack>,
    pub own_fleet: Option<FleetId>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AttackGroupView {
    pub id: OperationId,
    pub revision: i64,
    pub initiator: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initiator_slowest: Option<ShipType>,
    pub target: MissionDestination,
    pub coordinates: Coordinates,
    pub arrival_at: Timestamp,
    pub joining_open: bool,
    pub can_join: bool,
    pub members: Vec<AttackGroupMemberView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invitations: Option<Vec<PlayerId>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DestroyedMoonRoute {
    pub moon: BodyId,
    pub parent: BodyId,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoundView4 {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub salvage_open: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub destroyed_moons: Vec<DestroyedMoonRoute>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empire_deletion: Option<EmpireDeletionStatus>,
    #[serde(default)]
    pub leads_alliance: bool,
    pub vacation: VacationView,
    #[serde(default)]
    pub attack_groups: Vec<AttackGroupView>,
    #[serde(default)]
    pub holdings: Vec<HeldFleetView>,
    #[serde(default)]
    pub depots: Vec<DepotView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homeworld_id: Option<BodyId>,
    #[serde(default)]
    pub missiles: Vec<MissileFlightView>,
    #[serde(default)]
    pub has_unread_reports: bool,
    #[serde(default)]
    pub player_names: PublicPlayerNames,
    #[serde(default)]
    pub arrival_pending: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joined_at_ms: Option<i64>,
    #[serde(default)]
    pub body_appearances: BodyAppearances,
    #[serde(flatten)]
    pub progression: BoundView3,
    pub missions: MissionView,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldQuery {
    pub context: QueryContext,
    #[serde(flatten)]
    pub query: WorldQueryKind,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum WorldQueryKind {
    JumpQuote { intent: JumpIntent },
    Tutorial,
    MissionSites,
    ResolveMissionSite { selection: SiteSelection },
    DepotSupplyQuote { intent: DepotSupplyIntent },
    AbandonmentQuote { body: BodyId },
    MissileQuote { intent: MissileIntent },
    Galaxy { galaxy: u32, system: u32 },
    ResolveDestination { selection: DestinationSelection },
    FleetQuote { intent: FleetIntent },
    FleetEstimate { intent: FleetIntent },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReportHeader4 {
    #[serde(default)]
    pub player_alliances: PublicPlayerAlliances,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<serde_json::Value>,
    pub id: ReportId,
    pub kind: String,
    pub observed_at: i64,
    pub read: bool,
    pub hidden: bool,
    #[serde(default)]
    pub starred: bool,
    /// Derived from the current recipient publication, never stored separately.
    #[serde(default)]
    pub shared: bool,
    pub fleet_investment: Option<String>,
    pub defense_investment: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReportDetail4 {
    #[serde(default)]
    pub player_alliances: PublicPlayerAlliances,
    #[serde(default)]
    pub player_names: PublicPlayerNames,
    pub header: ReportHeader4,
    pub payload: serde_json::Value,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReportArrivals4 {
    /// Recipient creation sequence fixed by the first page's cursor.
    pub through: String,
    pub created: std::collections::BTreeMap<ReportId, String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReportsPage4 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrivals: Option<ReportArrivals4>,
    /// Unread Inbox count, capped at the badge limit, independent of this page.
    #[serde(default)]
    pub unread_count: u32,
    #[serde(default)]
    pub player_names: PublicPlayerNames,
    pub items: Vec<ReportHeader4>,
    pub next_cursor: Option<String>,
    pub has_more: bool,
    pub as_of_ms: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportsQuery4 {
    pub context: QueryContext,
    pub cursor: Option<String>,
    pub kind: Option<String>,
    pub limit: u32,
    pub include_hidden: bool,
    #[serde(default)]
    pub filter: ReportFilter4,
}
/// Optional filters preserve the legacy include_hidden query semantics.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct ReportFilter4 {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_body: Option<BodyId>,
    pub hidden: Option<bool>,
    pub unread_only: bool,
    pub starred_only: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shared_only: bool,
    pub sort: ReportSort4,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReportSort4 {
    #[default]
    Newest,
    Oldest,
    Total,
    Fleet,
    Defenses,
}
/// HTTP-safe projection; domain evidence and its numeric quantities stay server-side.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MilestoneReceiptView {
    pub id: OperationId,
    pub program: String,
    pub definition_version: u32,
    pub objective: String,
    pub explanation: String,
    pub beneficiary: PlayerId,
    pub homeworld: BodyId,
    pub resources: ResourceDto,
    pub granted_by: InputId,
    pub granted_at: OrderKey,
}
impl From<MilestoneReceipt> for MilestoneReceiptView {
    fn from(receipt: MilestoneReceipt) -> Self {
        Self {
            id: receipt.id,
            program: receipt.program,
            definition_version: receipt.definition_version,
            objective: receipt.objective,
            explanation: receipt.explanation,
            beneficiary: receipt.beneficiary,
            homeworld: receipt.homeworld,
            resources: receipt.resources.into(),
            granted_by: receipt.granted_by,
            granted_at: receipt.granted_at,
        }
    }
}

impl<S: GameStore> GameService<S> {
    /// Authenticated private receipts; no public grant or claim action is exposed.
    pub async fn milestone_receipts(
        &self,
        p: Principal,
        context: QueryContext,
    ) -> Result<ReadSnapshot<BoundWorld<Vec<MilestoneReceiptView>>>, ServiceError> {
        Self::principal(p, context.binding)?;
        self.store.bot_observe(context.binding).await?;
        let ReadSnapshot {
            facts: (facts, revision),
            progress,
        } = self.store.bound_world(context.binding).await?;
        let data = objective_receipts(&facts.state, p.player)
            .map_err(|_| ServiceError::InvariantFailure)?
            .into_iter()
            .map(MilestoneReceiptView::from)
            .collect();
        Ok(ReadSnapshot {
            progress,
            facts: BoundWorld {
                protocol: 4,
                binding: context.binding,
                request_id: context.request_id,
                viewer_revision: revision.to_string(),
                sampled_at: facts.at,
                as_of_ms: facts.at,
                data,
            },
        })
    }

    pub async fn world_presence(
        &self,
        p: Principal,
        e: CommandEnvelopeV4,
    ) -> Result<BoundReceipt, ServiceError> {
        Self::principal(p, e.binding)?;
        if !matches!(
            e.domain()?,
            Command::World {
                action: WorldAction::RecordForegroundPresence {
                    paired_command_id: None,
                    ..
                }
            }
        ) {
            return Err(ServiceError::Malformed);
        }
        Ok(self.store.bound_presence4(e).await?)
    }

    pub async fn machine_submit(
        &self,
        p: Principal,
        e: CommandEnvelopeV4,
    ) -> Result<BoundReceipt, ServiceError> {
        Self::principal(p, e.binding)?;
        machine_action(e.clone())?;
        Ok(self.store.bound_machine_admit4(e).await?)
    }
    pub async fn world_submit(
        &self,
        p: Principal,
        pair: ForegroundAction,
    ) -> Result<BoundReceipt, ServiceError> {
        Self::principal(p, pair.gameplay.binding)?;
        pair.validate()?;
        Ok(self.store.bound_admit4(pair).await?)
    }
    pub async fn world_query(
        &self,
        p: Principal,
        q: WorldQuery,
    ) -> Result<ReadSnapshot<BoundWorld<serde_json::Value>>, ServiceError> {
        Self::principal(p, q.context.binding)?;
        self.store.bot_observe(q.context.binding).await?;
        if let Some(result) = self.store.bot_world_query(q.clone()).await? {
            return Ok(result);
        }
        let ReadSnapshot {
            facts: (facts, rev),
            progress,
        } = self
            .store
            .bound_world_query(q.context.binding, q.query.clone())
            .await?;
        let data = match q.query {
            WorldQueryKind::Tutorial => serde_json::to_value(tutorial_view(
                &facts.state,
                &facts.rules,
                p.player,
                facts.at,
            )?),
            WorldQueryKind::MissionSites => {
                let world =
                    world_facts(&facts.state).map_err(|_| ServiceError::InvariantFailure)?;
                let sites = world
                    .records
                    .mission_sites
                    .values()
                    .filter(|site| {
                        site.creation.issuance.beneficiary == p.player
                            && site.disclosed()
                            && !site.retired()
                    })
                    .map(|site| {
                        site.view(facts.state.universe, facts.state.epoch, p.player)
                            .map(MissionSiteView::from)
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(crate::mission_sites::site_error)?;
                serde_json::to_value(sites)
            }
            WorldQueryKind::ResolveMissionSite { selection } => {
                let world =
                    world_facts(&facts.state).map_err(|_| ServiceError::InvariantFailure)?;
                if !world.site_fleets_enabled {
                    return Err(ServiceError::GameRejected(GameError::UnavailableContent));
                }
                let site = world
                    .records
                    .mission_sites
                    .get(&selection.id)
                    .ok_or(ServiceError::NotFound)?;
                site.resolve(facts.state.universe, facts.state.epoch, p.player, selection)
                    .map_err(crate::mission_sites::site_error)?;
                serde_json::to_value(MissionDestination::Site { selection })
            }
            WorldQueryKind::Galaxy { galaxy, system } => {
                let system = galaxy_system(
                    &facts.state,
                    p.player,
                    galaxy,
                    system,
                    facts.at,
                    &facts.rules,
                )
                .map_err(ServiceError::GameRejected)?;
                let ids = system
                    .positions
                    .iter()
                    .filter_map(|p| p.body.as_ref().map(|b| b.owner))
                    .collect();
                let names = self.public_names(q.context.binding, ids).await?;
                let bodies = system
                    .positions
                    .iter()
                    .filter_map(|p| p.body.as_ref().map(|b| b.id))
                    .collect::<Vec<_>>();
                let body_appearances = if bodies.is_empty() {
                    BodyAppearances::new()
                } else {
                    self.store
                        .body_appearances(q.context.binding, bodies)
                        .await?
                };
                serde_json::to_value(public_players::NamedGalaxy {
                    system,
                    player_names: names,
                    body_appearances,
                })
            }
            WorldQueryKind::ResolveDestination { selection } => serde_json::to_value(
                resolve_destination(&facts.state, selection, &facts.rules)
                    .map_err(ServiceError::GameRejected)?,
            ),
            WorldQueryKind::FleetEstimate { intent } => serde_json::to_value(
                estimate_fleet(&facts.state, p.player, &intent, &facts.rules)
                    .map_err(ServiceError::GameRejected)?,
            ),
            WorldQueryKind::AbandonmentQuote { body } => serde_json::to_value(
                quote_abandonment(&facts.state, p.player, body, facts.at, &facts.rules)
                    .map_err(ServiceError::GameRejected)?,
            ),
            WorldQueryKind::JumpQuote { intent } => serde_json::to_value(
                quote_jump(&facts.state, p.player, &intent, facts.at, &facts.rules)
                    .map_err(ServiceError::GameRejected)?,
            ),
            WorldQueryKind::DepotSupplyQuote { intent } => serde_json::to_value(
                quote_depot_supply(&facts.state, p.player, &intent, facts.at, &facts.rules)
                    .map_err(ServiceError::GameRejected)?,
            ),
            WorldQueryKind::MissileQuote { intent } => serde_json::to_value(
                quote_missiles(&facts.state, p.player, &intent, facts.at, &facts.rules)
                    .map_err(ServiceError::GameRejected)?,
            ),
            WorldQueryKind::FleetQuote { intent } => serde_json::to_value(
                quote_fleet_with_odds(&facts.state, p.player, &intent, facts.at, &facts.rules)
                    .map_err(ServiceError::GameRejected)?,
            ),
        }
        .map_err(|_| ServiceError::InvariantFailure)?;
        Ok(ReadSnapshot {
            progress,
            facts: BoundWorld {
                protocol: 4,
                binding: q.context.binding,
                request_id: q.context.request_id,
                viewer_revision: rev.to_string(),
                sampled_at: facts.at,
                as_of_ms: facts.at,
                data,
            },
        })
    }
    pub async fn world_view(
        &self,
        p: Principal,
        c: QueryContext,
    ) -> Result<ReadSnapshot<BoundView4>, ServiceError> {
        let snapshot = self.read_viewer_snapshot(p, c.binding).await?;
        self.project_world_snapshot(p, c, snapshot).await
    }

    pub(crate) async fn project_world_snapshot(
        &self,
        p: Principal,
        c: QueryContext,
        snapshot: ReadSnapshot<ViewerSnapshot>,
    ) -> Result<ReadSnapshot<BoundView4>, ServiceError> {
        let binding = c.binding;
        let mut projected =
            snapshot.try_map(|snapshot| projection::world_projection(&snapshot, p.player, c))?;
        // Current labels are presentation metadata; never rewrite immutable fleet terms.
        let destinations: std::collections::BTreeSet<_> = projected
            .facts
            .missions
            .fleets
            .iter()
            .filter_map(|fleet| match fleet.intent.destination {
                MissionDestination::Body { id, .. } => Some(id),
                _ => None,
            })
            .chain(
                projected
                    .facts
                    .missions
                    .incoming
                    .iter()
                    .filter_map(|fleet| fleet.origin_body),
            )
            .filter(|id| {
                !projected
                    .facts
                    .progression
                    .bodies
                    .iter()
                    .any(|body| body.id == *id)
            })
            .collect();
        if !destinations.is_empty() {
            projected.facts.progression.destinations = self
                .store
                .public_fleet_destinations(binding, destinations.into_iter().collect())
                .await?;
        }
        projected.facts.player_names = self
            .public_names(
                binding,
                projected
                    .facts
                    .missions
                    .incoming
                    .iter()
                    .map(|f| f.sender)
                    .chain(projected.facts.missiles.iter().map(|f| f.attacker))
                    .chain(projected.facts.holdings.iter().map(|f| f.owner))
                    .chain(projected.facts.attack_groups.iter().flat_map(|g| {
                        g.members
                            .iter()
                            .map(|m| m.owner)
                            .chain([g.initiator])
                            .chain(g.invitations.iter().flatten().copied())
                    }))
                    .collect(),
            )
            .await?;
        let arrival = self
            .store
            .arrival_presentation(
                binding,
                projected
                    .facts
                    .progression
                    .bodies
                    .iter()
                    .map(|body| body.id)
                    .collect(),
            )
            .await?;
        projected.facts.arrival_pending = arrival.pending;
        projected.facts.joined_at_ms = arrival.joined_at_ms;
        projected.facts.body_appearances = arrival.appearances;
        Ok(projected)
    }
    pub async fn reports4(
        &self,
        p: Principal,
        q: ReportsQuery4,
    ) -> Result<ReadSnapshot<BoundWorld<ReportsPage4>>, ServiceError> {
        Self::principal(p, q.context.binding)?;
        self.store.bot_observe(q.context.binding).await?;
        if !(1..=100).contains(&q.limit) {
            return Err(ServiceError::Malformed);
        }
        let ReadSnapshot {
            facts: (mut page, rev),
            progress,
        } = self.store.world_reports(q.clone()).await?;
        page.player_names = self
            .public_names(
                q.context.binding,
                page.items
                    .iter()
                    .filter_map(|header| header.preview.as_ref())
                    .flat_map(public_players::report_players)
                    .collect(),
            )
            .await?;
        Ok(ReadSnapshot {
            progress,
            facts: BoundWorld {
                protocol: 4,
                binding: q.context.binding,
                request_id: q.context.request_id,
                viewer_revision: rev.to_string(),
                sampled_at: page.as_of_ms,
                as_of_ms: page.as_of_ms,
                data: page,
            },
        })
    }
    pub async fn report4(
        &self,
        p: Principal,
        c: QueryContext,
        id: ReportId,
    ) -> Result<ReadSnapshot<BoundWorld<ReportDetail4>>, ServiceError> {
        Self::principal(p, c.binding)?;
        self.store.bot_observe(c.binding).await?;
        let ReadSnapshot {
            facts: (mut detail, at, rev),
            progress,
        } = self.store.world_report(c.binding, id).await?;
        detail.player_names = self
            .public_names(c.binding, public_players::report_players(&detail.payload))
            .await?;
        Ok(ReadSnapshot {
            progress,
            facts: BoundWorld {
                protocol: 4,
                binding: c.binding,
                request_id: c.request_id,
                viewer_revision: rev.to_string(),
                sampled_at: at,
                as_of_ms: at,
                data: detail,
            },
        })
    }
}

/// Pure evaluator projection; only test-support operators can load its inputs.
#[cfg(feature = "test-support")]
pub fn lab_world_projection(
    snapshot: &ViewerSnapshot,
    context: QueryContext,
) -> Result<BoundView4, ServiceError> {
    projection::world_projection(snapshot, context.binding.player, context)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn galaxy_query_decodes_flat_tag() {
        let binding = Binding {
            account: AccountId::default(),
            player: PlayerId::default(),
            universe: UniverseId::default(),
            epoch: Epoch::default(),
        };
        let value = serde_json::json!({"context":{"binding":binding,"request_id":uuid::Uuid::nil()},"type":"Galaxy","galaxy":1,"system":1});
        let parsed = serde_json::from_value::<WorldQuery>(value);
        assert!(parsed.is_ok(), "{parsed:?}");
        let extra = serde_json::json!({"context":{"binding":binding,"request_id":uuid::Uuid::nil()},"type":"Galaxy","galaxy":1,"system":1,"private":true});
        assert!(serde_json::from_value::<WorldQuery>(extra).is_err());
    }
}

#[cfg(test)]
mod phalanx_contract_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn scan_is_only_a_bound_command_and_preview_does_not_copy_rows_or_private_metadata() {
        let id = uuid::Uuid::from_u128(1);
        let binding = Binding {
            account: AccountId(id),
            player: PlayerId(id),
            universe: UniverseId(id),
            epoch: Epoch(id),
        };
        let value = json!({"protocol":4,"binding":binding,"command_id":id,"command":{"type":"World","action":{"type":"ScanPlanet","source_moon":id,"target_planet":id}}});
        let envelope: CommandEnvelopeV4 = serde_json::from_value(value).unwrap();
        assert!(matches!(
            envelope.domain().unwrap(),
            Command::World {
                action: WorldAction::ScanPlanet { .. }
            }
        ));
        assert!(
            serde_json::from_value::<WorldQueryKind>(
                json!({"type":"ScanPlanet","source_moon":id,"target_planet":id})
            )
            .is_err()
        );
        let payload = json!({"kind":"Phalanx","observation":{"version":"V1","report":{"id":id,"source":{},"target":{},"at":1000,"cost":"5000000000","rows":[{"owner":{"id":id,"name":"Historical"}}]}},"private_revision":99});
        let preview = crate::report_preview(&payload);
        assert_eq!(
            preview,
            json!({"kind":"Phalanx","source":{},"target":{},"at":1000,"cost":"5000000000"})
        );
        assert!(public_players::report_players(&payload).is_empty());
        assert!(!crate::shareable_report(&payload));
    }
}
