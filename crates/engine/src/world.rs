//! R3 mission facts and atomic replacements. Never serialized as a public view.
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mission {
    Transport,
    Harvest,
    Espionage,
    Attack,
    DestroyMoon,
    Deploy,
    Colonize,
    Hold,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum MissionDestination {
    Site {
        selection: SiteSelection,
    },
    EmptyPosition {
        coordinates: Coordinates,
        #[serde(with = "decimal_wire")]
        slot_revision: i64,
    },
    Body {
        id: BodyId,
        expected_kind: BodyKind,
        expected_owner: PlayerId,
    },
    Debris {
        coordinates: Coordinates,
        field_identity: OperationId,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum DestinationSelection {
    EmptyPositionAt {
        coordinates: Coordinates,
    },
    BodyAt {
        coordinates: Coordinates,
        kind: BodyKind,
    },
    DebrisAt {
        coordinates: Coordinates,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestStack {
    pub owner: PlayerId,
    pub ship_type: ShipType,
    #[serde(with = "decimal_wire")]
    pub count: i64,
}
/// Fixed whole-unit cargo (in micro-units), followed by ordered groups to fill.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FleetCargoFill {
    #[serde(with = "resource_strings")]
    pub minimum: Resources,
    pub groups: Vec<Vec<ResourceKind>>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FleetIntent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cargo_fill: Option<FleetCargoFill>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_group: Option<OperationId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold_hours: Option<u32>,
    pub origin: BodyId,
    pub destination: MissionDestination,
    pub mission: Mission,
    pub ships: Vec<ManifestStack>,
    #[serde(with = "resource_strings")]
    pub cargo: Resources,
    pub speed_percent: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FleetTermsData {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cargo_profile: Option<FlightCargoProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_revision: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holding: Option<HoldingTerms>,
    pub intent: FleetIntent,
    pub profile_hash: Hash,
    pub distance: i64,
    pub speeds: Vec<(ShipType, String)>,
    pub duration_ms: i64,
    #[serde(with = "decimal_wire")]
    pub fuel: i64,
    #[serde(with = "decimal_wire")]
    pub capacity: i64,
    #[serde(with = "decimal_wire")]
    pub maximum_payload: i64,
    #[serde(with = "decimal_wire")]
    pub slot_limit: i64,
    pub terms_hash: Hash,
}
/// Whole units per surviving hull, fixed when the launch terms are accepted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightCargoProfile {
    #[serde(deserialize_with = "crate::persisted::unique_map")]
    pub per_ship: BTreeMap<ShipType, i64>,
    pub harvest_per_recycler: i64,
}
pub type FleetTerms = Persisted<FleetTermsData>;
impl crate::persisted::private::Sealed for FleetTermsData {}
impl PersistedFormat for FleetTermsData {
    fn verify_original(value: &serde_json::Value) -> Result<(), String> {
        crate::persisted::verify_terms(value, "terms")
    }
    fn validate_interpretation(&self) -> Result<(), String> {
        let ships: std::collections::BTreeSet<_> =
            self.intent.ships.iter().map(|s| s.ship_type).collect();
        let speeds: std::collections::BTreeSet<_> = self.speeds.iter().map(|s| s.0).collect();
        if let Some(profile) = &self.cargo_profile
            && (profile.per_ship.keys().copied().collect::<BTreeSet<_>>() != ships
                || profile.per_ship.values().any(|&n| n < 0)
                || profile.harvest_per_recycler < 0)
        {
            return Err("inconsistent flight cargo profile".into());
        }
        if ships.len() != self.intent.ships.len()
            || speeds.len() != self.speeds.len()
            || ships != speeds
        {
            return Err("duplicate or inconsistent fleet identifiers".into());
        }
        Ok(())
    }
}
impl FleetTermsData {
    /// Finish a new quote or explicitly edited fixture; accepted terms expose no mutation.
    pub fn seal(mut self) -> FleetTerms {
        self.terms_hash = Hash(String::new());
        self.terms_hash = hash(&serde_json::json!({"protocol":4,"terms":self}));
        Persisted::from_new(self)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissionLeg {
    Outbound,
    Holding,
    Returning,
    Returned,
    Destroyed,
    Colonized,
    Deployed,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionAuthorization {
    pub actor: PlayerId,
    pub target_owner: Option<PlayerId>,
    pub at: Timestamp,
    pub input: InputId,
    pub policy_hash: Hash,
}
/// Causal transition evidence, independent of reports and timing. Missing means
/// historical unknown, never an inferred recall or natural return.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MissionReturnReason {
    VoluntaryRecall,
    InvalidTarget,
    MissionComplete,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionFleet {
    /// Private evidence of wartime launch, including the affiliations in effect before
    /// any same-millisecond peace, kick, or departure committed after this fleet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub war_launch: Option<WarLaunch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raid: Option<RaidProvenance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_reason: Option<MissionReturnReason>,
    pub id: FleetId,
    pub owner: PlayerId,
    pub intent: FleetIntent,
    pub origin_coordinates: Coordinates,
    pub destination_coordinates: Coordinates,
    pub terms: FleetTerms,
    pub authorization: MissionAuthorization,
    pub ships: Vec<ShipStack>,
    pub cargo: Resources,
    pub launched_at: Timestamp,
    pub due_at: Timestamp,
    pub generation: i64,
    pub leg: MissionLeg,
    pub revision: i64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaidProvenance {
    pub encounter: InputId,
    pub loot: Resources,
}
impl MissionFleet {
    pub fn active(&self) -> bool {
        matches!(
            self.leg,
            MissionLeg::Outbound | MissionLeg::Holding | MissionLeg::Returning
        )
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum WorldAction {
    JumpShips {
        intent: JumpIntent,
        expected_terms_hash: Hash,
    },
    SetTutorialPresentation {
        beginner: bool,
    },
    OpenTutorial,
    ReviewProductionSettings,
    ScanPlanet {
        source_moon: BodyId,
        target_planet: BodyId,
    },
    RequestEmpireDeletion,
    CancelEmpireDeletion,
    EnterVacation,
    ExitVacation,
    CreateAttackGroup {
        fleet: FleetId,
    },
    InviteAttackGroup {
        group: OperationId,
        player: PlayerId,
    },
    RevokeAttackGroupInvitation {
        group: OperationId,
        player: PlayerId,
    },
    SupplyHoldingFleet {
        intent: DepotSupplyIntent,
        expected_terms_hash: Hash,
    },
    AbandonPlanet {
        body: BodyId,
        expected_terms_hash: Hash,
    },
    LaunchMissiles {
        intent: MissileIntent,
        expected_terms_hash: Hash,
    },
    ScrapMissiles {
        body: BodyId,
        item: MissileId,
        #[serde(with = "decimal_wire")]
        count: i64,
    },
    RenamePlanet {
        body: BodyId,
        name: String,
    },
    RecordForegroundPresence {
        body: Option<BodyId>,
        cause: PresenceCause,
        paired_command_id: Option<CommandId>,
    },
    LaunchFleet {
        intent: FleetIntent,
        expected_terms_hash: Hash,
    },
    RecallMission {
        fleet: FleetId,
    },
    MarkReportRead {
        report: ReportId,
    },
    MarkReportsRead {
        reports: Vec<ReportId>,
    },
    SetReportStarred {
        report: ReportId,
        starred: bool,
    },
    SetReportsHidden {
        reports: Vec<ReportId>,
        hidden: bool,
    },
    ArchiveReport {
        report: ReportId,
        revoke_share: bool,
    },
    SetReportHidden {
        report: ReportId,
        hidden: bool,
    },
}
impl WorldAction {
    /// Recipient preferences whose facts and locks must be loaded together.
    pub fn report_ids(&self) -> Vec<ReportId> {
        match self {
            Self::MarkReportRead { report }
            | Self::ArchiveReport { report, .. }
            | Self::SetReportHidden { report, .. }
            | Self::SetReportStarred { report, .. } => vec![*report],
            Self::MarkReportsRead { reports } | Self::SetReportsHidden { reports, .. } => reports
                .iter()
                .copied()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            _ => vec![],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissionReport {
    pub id: ReportId,
    pub event: InputId,
    pub kind: String,
    pub at: Timestamp,
    pub fleet: Option<FleetId>,
    pub rules_hash: Hash,
    pub payloads: BTreeMap<PlayerId, serde_json::Value>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipientReportState {
    pub report: ReportId,
    pub recipient: PlayerId,
    pub read: bool,
    pub hidden: bool,
    #[serde(default)]
    pub starred: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldRecords {
    #[serde(default, skip_serializing_if = "WarRelations::is_empty")]
    pub war_relations: WarRelations,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attack_contacts: BTreeMap<PlayerId, RecentAttackContacts>,
    /// Bashing decisions derived from moderation receipts for the loaded attackers.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bashing_bans: BTreeMap<PlayerId, BashingBanHistory>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub destroyed_moons: BTreeMap<BodyId, DestroyedMoon>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gate_uses: BTreeMap<BodyId, GateUse>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tutorial_preferences: BTreeMap<PlayerId, TutorialPreference>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mission_sites: BTreeMap<SiteId, MissionSite>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub objective_runs: BTreeMap<OperationId, ObjectiveRun>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub moons: BTreeMap<BodyId, MoonGenesis>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attack_groups: BTreeMap<OperationId, AttackGroup>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub depot_supplies: BTreeMap<InputId, DepotSupply>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub abandonments: BTreeMap<BodyId, Abandonment>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub missiles: BTreeMap<OperationId, MissileFlight>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub colonies: BTreeMap<BodyId, ColonyGenesis>,
    pub policies: BTreeMap<PlayerId, PlayerPolicy>,
    pub activity: BTreeMap<BodyId, BodyActivity>,
    pub lots: Vec<CatalogHolding>,
    pub fleets: BTreeMap<FleetId, MissionFleet>,
    pub debris: BTreeMap<OperationId, DebrisField>,
    pub reports: BTreeMap<ReportId, MissionReport>,
    pub report_states: Vec<RecipientReportState>,
    pub presence: BTreeMap<InputId, PresenceLink>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldFacts {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub covered_gate_bodies: BTreeSet<BodyId>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub machine_players: BTreeSet<PlayerId>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub site_fleets_enabled: bool,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub covered_sites: BTreeSet<SiteId>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub covered_site_players: BTreeSet<PlayerId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phalanx: Option<PhalanxScanFacts>,
    /// Complete own missiles and foreign holding fleets, including covered absence.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub covered_vacation_players: BTreeSet<PlayerId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alliance_leaders: Option<BTreeSet<PlayerId>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holding_relationships: Option<HoldingRelationships>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub covered_depot_sources: BTreeSet<BodyId>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub homeworlds: BTreeMap<PlayerId, BodyId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub planet_slots: Vec<PlanetSlot>,
    pub records: WorldRecords,
    pub secret: [u8; 32],
    pub covered_players: BTreeSet<PlayerId>,
    pub covered_coordinates: BTreeSet<(u32, u32, u32)>,
    pub covered_reports: BTreeSet<ReportId>,
    pub requested_pair: Option<PresenceLink>,
    pub revision: i64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldChanges {
    pub records: WorldRecords,
    pub score_deltas: Vec<ScoreLedgerDelta>,
    pub audits: Vec<serde_json::Value>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldRules {
    /// Omitted in retained universes. Applied only to completed Hyperspace Technology.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hyperspace_cargo_percent_per_level: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moon_destruction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jump_gates: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phalanx: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_groups: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missiles: Option<MissileRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colonization: Option<ColonizationRules>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raiding: Option<String>,
    pub combat: CombatRules,
    pub detector: String,
    pub rng: String,
    pub protection: String,
    /// Saved omission retains the historical ratio and identity through Ruleset.
    #[serde(default = "default_beginner_protection_multiplier")]
    pub beginner_protection_multiplier: u32,
    pub debris_cleanup: String,
    pub moons: bool,
}
fn default_beginner_protection_multiplier() -> u32 {
    5
}
impl WorldRules {
    pub fn validate(&self) -> Result<(), RulesError> {
        if self
            .moon_destruction
            .as_deref()
            .is_some_and(|id| id != MOON_DESTRUCTION_PROFILE)
        {
            return Err(RulesError::Unsupported);
        }
        if self
            .jump_gates
            .as_deref()
            .is_some_and(|p| p != JUMP_GATE_PROFILE)
        {
            return Err(RulesError::Unsupported);
        }
        if self
            .phalanx
            .as_deref()
            .is_some_and(|p| p != PHALANX_PROFILE_V1)
        {
            return Err(RulesError::Unsupported);
        }
        if self
            .attack_groups
            .as_deref()
            .is_some_and(|v| v != "oi-group-attack-v1")
        {
            return Err(RulesError::Unsupported);
        }
        if self
            .holding
            .as_ref()
            .is_some_and(|v| v != "allied-holding-depot-v1")
        {
            return Err(RulesError::Unsupported);
        }
        if let Some(m) = &self.missiles {
            m.validate()?;
        }
        if self
            .hyperspace_cargo_percent_per_level
            .is_some_and(|p| !(1..=100).contains(&p))
        {
            return Err(RulesError::Range);
        }
        if self.beginner_protection_multiplier == 0 {
            return Err(RulesError::Range);
        }
        if let Some(c) = &self.colonization {
            c.validate()?;
        }
        if self
            .raiding
            .as_deref()
            .is_some_and(|v| !matches!(v, CLASSIC_RAID_LOOT_PROFILE | FILL_METAL_RAID_LOOT_PROFILE))
        {
            return Err(RulesError::InvalidReference);
        }
        if self.detector != "oi-counterespionage-reconstructed-v1"
            || self.rng != "oi-hmac-sha256-stream-v1"
            || self.protection != "exact-invested-5to1-5000-v1"
            || self.debris_cleanup != "monday-utc-existing-marker-v1"
        {
            return Err(RulesError::InvalidReference);
        }
        if !self.combat.supported_policy() {
            return Err(RulesError::Unsupported);
        }
        self.combat.validate().map_err(|_| RulesError::Range)
    }
}
pub mod resource_strings {
    use super::*;
    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct R {
        #[serde(with = "decimal_wire")]
        metal: i64,
        #[serde(with = "decimal_wire")]
        crystal: i64,
        #[serde(with = "decimal_wire")]
        deuterium: i64,
    }
    pub fn serialize<S: serde::Serializer>(r: &Resources, s: S) -> Result<S::Ok, S::Error> {
        R {
            metal: r.metal,
            crystal: r.crystal,
            deuterium: r.deuterium,
        }
        .serialize(s)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Resources, D::Error> {
        let r = R::deserialize(d)?;
        Ok(Resources {
            metal: r.metal,
            crystal: r.crystal,
            deuterium: r.deuterium,
        })
    }
}
pub fn world_facts(s: &GameState) -> Result<&WorldFacts, InvariantError> {
    s.world
        .as_deref()
        .ok_or_else(|| InvariantError("missing mandatory R3 facts".into()))
}

/// None is retained historical unknown and is compatible with legacy writers.
/// Explicit scan readiness rejects unknown deployment returns; ordinary gameplay
/// and schema deployment must still accept them while scans are disabled.
pub fn validate_mission_return_reason(f: &MissionFleet) -> Result<(), InvariantError> {
    if f.return_reason.is_some()
        && matches!(
            f.leg,
            MissionLeg::Outbound
                | MissionLeg::Holding
                | MissionLeg::Deployed
                | MissionLeg::Colonized
        )
        || f.intent.mission == Mission::Deploy
            && f.return_reason == Some(MissionReturnReason::MissionComplete)
    {
        return Err(InvariantError("inconsistent mission return reason".into()));
    }
    Ok(())
}
