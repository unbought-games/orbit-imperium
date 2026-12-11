use crate::*;
use orbit_engine::ReportId;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ReportShareOptions {
    pub include_identity: bool,
    pub include_coordinates: bool,
}
fn public_observation() -> ReportShareOptions {
    ReportShareOptions {
        include_identity: true,
        include_coordinates: true,
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum ReportShareAction {
    Status,
    Create {
        #[serde(default = "public_observation")]
        options: ReportShareOptions,
    },
    Revoke,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReportShareRequest {
    pub context: QueryContext,
    pub action: ReportShareAction,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReportShareStatus {
    pub header: ReportHeader4,
    pub viewer_revision: String,
    pub token: Option<uuid::Uuid>,
    pub options: Option<ReportShareOptions>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SharedReport {
    #[serde(default)]
    pub player_kinds: BTreeMap<String, PlayerKind>,
    pub report: ReportId,
    pub observed_at: i64,
    pub options: ReportShareOptions,
    pub player_names: BTreeMap<String, String>,
    #[serde(default)]
    pub player_alliances: BTreeMap<String, AllianceIdentity>,
    pub payload: Value,
}
impl<S: GameStore> GameService<S> {
    pub async fn report_share(
        &self,
        principal: Principal,
        report: ReportId,
        request: ReportShareRequest,
    ) -> Result<ReportShareStatus, ServiceError> {
        Self::principal(principal, request.context.binding)?;
        self.store
            .report_share_request(report, request)
            .await
            .map_err(Into::into)
    }
    pub async fn shared_report(&self, token: uuid::Uuid) -> Result<SharedReport, ServiceError> {
        self.store.shared_report(token).await.map_err(Into::into)
    }
}

// Explicit recursive allowlist: never serialize the stored recipient document wholesale.
// Scalar leaves also reject objects/arrays, so future nested private data fails closed.
fn fields(source: &Value, keys: &[&str]) -> Value {
    Value::Object(
        keys.iter()
            .filter_map(|key| {
                source
                    .get(*key)
                    .filter(|v| !v.is_object() && !v.is_array())
                    .map(|v| ((*key).into(), v.clone()))
            })
            .collect(),
    )
}
fn array(source: &Value, project: fn(&Value) -> Value) -> Value {
    Value::Array(
        source
            .as_array()
            .into_iter()
            .flatten()
            .map(project)
            .collect(),
    )
}
fn resources(v: &Value) -> Value {
    fields(v, &["metal", "crystal", "deuterium"])
}
fn coordinates(v: &Value) -> Value {
    fields(v, &["galaxy", "system", "position"])
}
fn shared_location(location: &Value, options: &ReportShareOptions) -> Value {
    let mut visible = fields(location, &["kind"]);
    if options.include_identity
        && let Some(name) = fields(location, &["name"]).get("name")
    {
        visible["name"] = name.clone();
    }
    if location.get("coordinates").is_some() {
        if options.include_coordinates {
            visible["coordinates"] = coordinates(&location["coordinates"]);
        } else {
            visible["coordinates_hidden"] = json!(true);
        }
    }
    visible
}
fn unit(v: &Value) -> Value {
    let mut out = fields(v, &["count", "ship_type"]);
    if v.get("item").is_some() {
        out["item"] = fields(&v["item"], &["kind", "id"]);
    }
    out
}
fn participant(v: &Value) -> Value {
    let mut out = fields(
        v,
        &[
            "owner",
            "side",
            "shots",
            "raw_attack_ticks",
            "shield_removed_ticks",
            "hull_removed_ticks",
            "explosions",
        ],
    );
    out["origin"] = fields(&v["origin"], &["Fleet", "Stationed"]);
    if v.get("units").is_some() {
        out["units"] = array(&v["units"], unit);
    }
    if let Some(technology) = v["technology"].as_array() {
        out["technology"] = Value::Array(
            technology
                .iter()
                .take(3)
                .filter(|v| v.is_u64())
                .cloned()
                .collect(),
        );
    }
    out
}
fn round(v: &Value) -> Value {
    let mut out = fields(
        v,
        &[
            "number",
            "shots",
            "raw_attack_ticks",
            "shield_removed_ticks",
            "hull_removed_ticks",
            "explosions",
        ],
    );
    for key in ["start", "end", "fire"] {
        if v.get(key).is_some() {
            out[key] = array(&v[key], participant);
        }
    }
    out
}
fn observed(v: &Value, project: fn(&Value) -> Value) -> Value {
    if v["visibility"] == "Known" {
        json!({"visibility":"Known", "value":project(&v["value"])})
    } else {
        json!({"visibility":"Unknown"})
    }
}
fn units(v: &Value) -> Value {
    array(v, unit)
}
fn buildings(v: &Value) -> Value {
    fields(v, &BUILDINGS)
}
fn research(v: &Value) -> Value {
    fields(v, &RESEARCH)
}

pub fn shareable_report(payload: &Value) -> bool {
    matches!(
        payload["kind"].as_str(),
        Some("Combat" | "ContactLost" | "Espionage")
    )
}

pub fn project_shared_report(
    report: ReportId,
    observed_at: i64,
    source: &Value,
    names: &PublicPlayerNames,
    options: ReportShareOptions,
) -> Result<SharedReport, StoreError> {
    project_shared_report_with_alliances(
        report,
        observed_at,
        source,
        names,
        &Default::default(),
        options,
    )
}

pub fn project_shared_report_with_alliances(
    report: ReportId,
    observed_at: i64,
    source: &Value,
    names: &PublicPlayerNames,
    alliances: &PublicPlayerAlliances,
    options: ReportShareOptions,
) -> Result<SharedReport, StoreError> {
    project_shared_report_with_identity(
        report,
        observed_at,
        source,
        names,
        alliances,
        &Default::default(),
        options,
    )
}

pub fn project_shared_report_with_identity(
    report: ReportId,
    observed_at: i64,
    source: &Value,
    names: &PublicPlayerNames,
    alliances: &PublicPlayerAlliances,
    kinds: &BTreeMap<PlayerId, PlayerKind>,
    options: ReportShareOptions,
) -> Result<SharedReport, StoreError> {
    let kind = source["kind"].as_str().ok_or(StoreError::CorruptData)?;
    let mut payload = fields(source, &["kind", "at", "observed_at"]);
    match kind {
        "Combat" => {
            if let Some(outcome) = source.get("moon_destruction") {
                payload["moon_destruction"] = fields(
                    outcome,
                    &[
                        "diameter_km",
                        "surviving_dreadnoughts",
                        "moon_chance_ppm",
                        "fleet_loss_ppm",
                        "moon_destroyed",
                        "fleet_lost",
                    ],
                );
            }
            if let Some(creation) = source.get("moon_creation") {
                // Public outcome only: never share the internal body ID or random evidence.
                payload["moon_creation"] = fields(creation, &["chance_percent", "diameter_km"]);
            }
            for key in ["outcome", "mission", "target_kind"] {
                if let Some(value) = fields(source, &[key]).get(key) {
                    payload[key] = value.clone();
                }
            }
            for key in [
                "participants",
                "survivors",
                "gross_losses",
                "recovered",
                "permanent_losses",
            ] {
                if source.get(key).is_some() {
                    payload[key] = array(&source[key], participant);
                }
            }
            // Locations are historical evidence and use the same independent
            // identity/coordinate controls as the report target. Keep the
            // recursive allowlist; never copy a location object wholesale.
            if let (Some(original), Some(projected)) = (
                source["participants"].as_array(),
                payload["participants"].as_array_mut(),
            ) {
                for (source, participant) in original.iter().zip(projected) {
                    if let Some(location) = source.get("location").filter(|v| v.is_object()) {
                        participant["location"] = shared_location(location, &options);
                    }
                }
            }
            payload["rounds"] = array(&source["rounds"], round);
            for key in ["debris", "loot", "own_cargo_loss"] {
                if source.get(key).is_some() {
                    payload[key] = resources(&source[key]);
                }
            }
            if options.include_identity {
                payload["target_name"] = fields(source, &["target_name"])["target_name"].clone();
            }
        }
        "ContactLost" => {
            if let Some(kind) = source.get("target_kind") {
                payload["target_kind"] = kind.clone();
            }
            payload["own_lost_ships"] = units(&source["own_lost_ships"]);
            payload["own_cargo_loss"] = resources(&source["own_cargo_loss"]);
        }
        "Espionage" => {
            payload["target"] = fields(&source["target"], &["owner", "kind"]);
            if options.include_identity {
                payload["target"]["name"] = fields(&source["target"], &["name"])["name"].clone();
            }
            if options.include_coordinates {
                payload["target"]["coordinates"] = coordinates(&source["target"]["coordinates"]);
            }
            payload["resources"] = observed(&source["resources"], resources);
            payload["fleet"] = observed(&source["fleet"], units);
            payload["defenses"] = observed(&source["defenses"], units);
            payload["buildings"] = observed(&source["buildings"], buildings);
            payload["research"] = observed(&source["research"], research);
            payload["activity"] = fields(&source["activity"], &["type", "minutes"]);
            payload["counterespionage"] = fields(
                &source["counterespionage"],
                &["probability_ppm", "detected"],
            );
        }
        _ => return Err(StoreError::NotFound),
    }
    if kind != "Espionage" && options.include_coordinates {
        payload["target"] = coordinates(&source["target"]);
    }
    let mut ids = BTreeMap::new();
    let mut player_names = BTreeMap::new();
    localize(
        &mut payload,
        names,
        options.include_identity,
        &mut ids,
        &mut player_names,
    );
    let player_alliances = if options.include_identity {
        ids.iter()
            .filter_map(|(original, local)| {
                if !player_names.contains_key(local) {
                    return None;
                }
                let player = PlayerId(uuid::Uuid::parse_str(original).ok()?);
                alliances.get(&player).map(|a| (local.clone(), a.clone()))
            })
            .collect()
    } else {
        BTreeMap::new()
    };
    let player_kinds = if options.include_identity {
        ids.iter()
            .filter_map(|(original, local)| {
                if !player_names.contains_key(local) {
                    return None;
                }
                let player = PlayerId(uuid::Uuid::parse_str(original).ok()?);
                kinds.get(&player).map(|kind| (local.clone(), *kind))
            })
            .collect()
    } else {
        BTreeMap::new()
    };
    Ok(SharedReport {
        player_kinds,
        report,
        observed_at,
        options,
        player_names,
        player_alliances,
        payload,
    })
}
fn localize(
    value: &mut Value,
    names: &PublicPlayerNames,
    include_identity: bool,
    ids: &mut BTreeMap<String, String>,
    labels: &mut BTreeMap<String, String>,
) {
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                if matches!(key.as_str(), "owner" | "Fleet" | "Stationed") {
                    if let Some(original) = value.as_str() {
                        let next = format!("participant-{}", ids.len() + 1);
                        let local = ids.entry(original.to_owned()).or_insert(next).clone();
                        if key == "owner" {
                            let name = include_identity
                                .then(|| {
                                    uuid::Uuid::parse_str(original)
                                        .ok()
                                        .and_then(|id| names.get(&PlayerId(id)).cloned())
                                })
                                .flatten()
                                .unwrap_or_else(|| {
                                    format!("Player {}", local.trim_start_matches("participant-"))
                                });
                            labels.insert(local.clone(), name);
                        }
                        *value = json!(local);
                    }
                } else {
                    localize(value, names, include_identity, ids, labels);
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                localize(value, names, include_identity, ids, labels);
            }
        }
        _ => {}
    }
}
const BUILDINGS: [&str; 18] = [
    "MetalMine",
    "CrystalMine",
    "DeuteriumSynthesizer",
    "SolarPlant",
    "MetalStorage",
    "CrystalStorage",
    "DeuteriumTank",
    "RoboticsFactory",
    "ResearchLab",
    "Shipyard",
    "FusionReactor",
    "NaniteFactory",
    "Terraformer",
    "MissileSilo",
    "AllianceDepot",
    "LunarBase",
    "SensorPhalanx",
    "JumpGate",
];
const RESEARCH: [&str; 16] = [
    "CombustionDrive",
    "ComputerTechnology",
    "EnergyTechnology",
    "EspionageTechnology",
    "WeaponsTechnology",
    "ShieldingTechnology",
    "ArmourTechnology",
    "LaserTechnology",
    "IonTechnology",
    "PlasmaTechnology",
    "HyperspaceTechnology",
    "ImpulseDrive",
    "HyperspaceDrive",
    "Astrophysics",
    "IntergalacticResearchNetwork",
    "GravitonTechnology",
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missile_intelligence_survives_previews_and_sharing_without_revealing_unknowns() {
        let defenses: Value = serde_json::from_str(include_str!(
            "../../../contracts/fixtures/espionage-missile-defenses.json"
        ))
        .unwrap();
        for visible in [true, false] {
            let section = if visible {
                defenses.clone()
            } else {
                json!({"visibility":"Unknown"})
            };
            let source = json!({"kind":"Espionage", "defenses":section});
            assert_eq!(
                crate::report_preview::report_preview(&source)["defenses"],
                section
            );
            let report = project_shared_report(
                ReportId::default(),
                1000,
                &source,
                &Default::default(),
                ReportShareOptions::default(),
            )
            .unwrap();
            assert_eq!(report.payload["defenses"], section);
        }
    }
    #[test]
    fn affiliation_sharing_follows_identity_consent_and_local_participant_ids() {
        let source: Value = serde_json::from_str(include_str!(
            "../../../contracts/fixtures/espionage-expanded.json"
        ))
        .unwrap();
        let player =
            PlayerId(uuid::Uuid::parse_str(source["target"]["owner"].as_str().unwrap()).unwrap());
        let hidden = PlayerId(uuid::Uuid::from_u128(88));
        let affiliation = AllianceIdentity {
            war_with_viewer: None,
            visual_identity: None,
            id: uuid::Uuid::from_u128(9),
            universe: UniverseId(uuid::Uuid::from_u128(10)),
            tag: "OLD".into(),
            name: "Historical alliance".into(),
        };
        let alliances =
            PublicPlayerAlliances::from([(player, affiliation.clone()), (hidden, affiliation)]);
        for include_identity in [false, true] {
            let report = project_shared_report_with_alliances(
                ReportId(uuid::Uuid::from_u128(11)),
                1000,
                &source,
                &Default::default(),
                &alliances,
                ReportShareOptions {
                    include_identity,
                    include_coordinates: false,
                },
            )
            .unwrap();
            assert!(
                !serde_json::to_string(&report)
                    .unwrap()
                    .contains(&player.to_string())
            );
            if include_identity {
                assert_eq!(report.player_alliances.len(), 1);
                assert_eq!(
                    report.player_alliances[report.payload["target"]["owner"].as_str().unwrap()]
                        .tag,
                    "OLD"
                );
            } else {
                assert!(report.player_alliances.is_empty());
                assert!(
                    !serde_json::to_string(&report)
                        .unwrap()
                        .contains("Historical alliance")
                );
            }
        }
    }
    #[test]
    fn publication_preserves_numbers_and_redacts_nested_private_fields_and_unknown_sections() {
        let mut source: Value = serde_json::from_str(include_str!(
            "../../../contracts/fixtures/espionage-expanded.json"
        ))
        .unwrap();
        source["private"] = json!("SECRET");
        source["target"]["private"] = json!("SECRET");
        source["resources"]["value"]["internal"] = json!("SECRET");
        source["fleet"] = json!({"visibility":"Unknown", "value":[{"private":"SECRET"}]});
        source["buildings"]["value"]["PrivateBuilding"] = json!(999);
        let names = PublicPlayerNames::from([(
            PlayerId(uuid::Uuid::parse_str(source["target"]["owner"].as_str().unwrap()).unwrap()),
            "Historical name".into(),
        )]);
        let report = project_shared_report(
            ReportId::default(),
            1000,
            &source,
            &names,
            ReportShareOptions::default(),
        )
        .unwrap();
        let serialized = serde_json::to_string(&report).unwrap();
        for private in [
            "SECRET",
            "PrivateBuilding",
            "Historical name",
            source["target"]["owner"].as_str().unwrap(),
            source["target"]["body"].as_str().unwrap(),
        ] {
            assert!(!serialized.contains(private), "leaked {private}");
        }
        assert_eq!(report.payload["fleet"], json!({"visibility":"Unknown"}));
        assert_eq!(
            report.payload["resources"]["value"]["metal"],
            source["resources"]["value"]["metal"]
        );
        assert!(report.payload["target"].get("coordinates").is_none());
        let report = project_shared_report(
            ReportId::default(),
            1000,
            &source,
            &names,
            ReportShareOptions {
                include_identity: true,
                include_coordinates: true,
            },
        )
        .unwrap();
        assert_eq!(
            report.payload["target"]["coordinates"],
            source["target"]["coordinates"]
        );
        assert!(report.player_names.values().any(|n| n == "Historical name"));
        assert_eq!(report.payload["fleet"], json!({"visibility":"Unknown"}));
    }
    #[test]
    fn combat_local_identifiers_join_counts_without_exposing_fleet_ids_or_return_time() {
        let owner = PlayerId(uuid::Uuid::from_u128(1));
        let fleet = uuid::Uuid::from_u128(2);
        let p = json!({"owner":owner,"origin":{"Fleet":fleet,"secret":"SECRET"},"side":"Attacker","technology":[1,2,3],"units":[{"item":{"kind":"Ship","id":"LightFighter","secret":"SECRET"},"count":"9007199254740991999","private":"SECRET"}]});
        let source = json!({"kind":"Combat","moon_creation":{"chance_percent":20,"diameter_km":8366,"moon":"SECRET","draw":0},"participants":[p.clone()],"survivors":[p.clone()],"rounds":[{"number":1,"start":[p.clone()],"end":[p.clone()],"fire":[p]}],"return_at":999999,"private":"SECRET","loot":{"metal":"9007199254740991999"}});
        let report = project_shared_report(
            ReportId::default(),
            1000,
            &source,
            &PublicPlayerNames::from([(owner, "Name then".into())]),
            ReportShareOptions {
                include_identity: true,
                include_coordinates: false,
            },
        )
        .unwrap();
        assert_eq!(
            report.payload["moon_creation"],
            json!({"chance_percent":20,"diameter_km":8366})
        );
        let text = serde_json::to_string(&report).unwrap();
        for private in [
            owner.to_string(),
            fleet.to_string(),
            "return_at".into(),
            "SECRET".into(),
        ] {
            assert!(!text.contains(&private));
        }
        assert_eq!(
            report.payload["participants"][0]["owner"],
            report.payload["survivors"][0]["owner"]
        );
        assert_eq!(
            report.payload["participants"][0]["origin"],
            report.payload["rounds"][0]["fire"][0]["origin"]
        );
        assert_eq!(
            report.payload["participants"][0]["units"][0]["count"],
            "9007199254740991999"
        );
        assert_eq!(report.payload["loot"]["metal"], "9007199254740991999");
    }
    #[test]
    fn combat_locations_obey_independent_sharing_controls_and_allowlists() {
        let source = json!({"kind":"Combat", "participants":[
            {"owner":"a", "side":"Attacker", "origin":{"Fleet":"f"},
                "location":{"name":"Launch colony", "kind":"Moon",
                    "coordinates":{"galaxy":2,"system":3,"position":4,"private":"SECRET"},
                    "private":"SECRET"}},
            {"owner":"b", "side":"Defender", "origin":{"Stationed":"p"},
                "location":{"name":"Target colony", "kind":"Planet",
                    "coordinates":{"galaxy":5,"system":6,"position":7}}},
            {"owner":"a", "side":"Attacker", "origin":{"Fleet":"legacy"}}
        ]});
        for include_identity in [false, true] {
            for include_coordinates in [false, true] {
                let report = project_shared_report(
                    ReportId::default(),
                    1000,
                    &source,
                    &Default::default(),
                    ReportShareOptions {
                        include_identity,
                        include_coordinates,
                    },
                )
                .unwrap();
                assert!(!serde_json::to_string(&report).unwrap().contains("SECRET"));
                for (index, name) in [(0, "Launch colony"), (1, "Target colony")] {
                    let location = &report.payload["participants"][index]["location"];
                    assert_eq!(location.get("name").is_some(), include_identity);
                    if include_identity {
                        assert_eq!(location["name"], name);
                    }
                    assert_eq!(location.get("coordinates").is_some(), include_coordinates);
                    assert_eq!(
                        location.get("coordinates_hidden").is_some(),
                        !include_coordinates
                    );
                    if include_coordinates {
                        assert_eq!(
                            location["coordinates"]["galaxy"],
                            source["participants"][index]["location"]["coordinates"]["galaxy"]
                        );
                    }
                }
                assert!(report.payload["participants"][2].get("location").is_none());
            }
        }
    }
    #[test]
    fn contact_lost_never_gains_defender_facts_even_when_publishing_everything() {
        let source = json!({"kind":"ContactLost","at":1000,"target_kind":"Moon","target":{"galaxy":1,"system":2,"position":3,"owner":"SECRET"},"participants":[{"owner":"SECRET"}],"outcome":"SECRET","own_lost_ships":[{"ship_type":"SmallCargo","count":"2","owner":"SECRET"}],"own_cargo_loss":{"metal":"100"}});
        let report = project_shared_report(
            ReportId::default(),
            1000,
            &source,
            &Default::default(),
            ReportShareOptions {
                include_identity: true,
                include_coordinates: true,
            },
        )
        .unwrap();
        assert!(!serde_json::to_string(&report).unwrap().contains("SECRET"));
        assert!(report.payload.get("outcome").is_none());
        assert_eq!(report.payload["target_kind"], "Moon");
        assert_eq!(report.payload["own_lost_ships"][0]["count"], "2");
        assert!(
            project_shared_report(
                ReportId::default(),
                0,
                &json!({"kind":"FutureKind"}),
                &Default::default(),
                Default::default()
            )
            .is_err()
        );
    }
}
