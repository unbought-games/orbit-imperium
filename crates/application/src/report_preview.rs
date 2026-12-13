use serde_json::{Map, Value};

/// A compact projection of the recipient's immutable observation, never live world facts.
/// The caller must select the authorized recipient's payload before projecting it.
pub fn report_preview(payload: &Value) -> Value {
    if payload["kind"] == "Phalanx" {
        let report = &payload["observation"]["report"];
        let mut preview = serde_json::json!({"kind":"Phalanx", "source":report["source"], "target":report["target"], "at":report["at"], "cost":report["cost"]});
        for key in ["target_name", "target_player_name"] {
            if let Some(name) = report.get(key).and_then(Value::as_str) {
                preview[key] = Value::String(name.to_owned());
            }
        }
        return preview;
    }
    if payload["kind"] == "SiteEncounter" {
        let mut preview = Map::new();
        for key in [
            "kind",
            "site",
            "fleet",
            "coordinates",
            "debris_policy",
            "debris",
            "loot",
            "cargo",
            "at",
        ] {
            if let Some(value) = payload.get(key) {
                preview.insert(key.into(), value.clone());
            }
        }
        if let Some(outcome) = payload["battle"].get("outcome") {
            preview.insert("outcome".into(), outcome.clone());
        }
        return Value::Object(preview);
    }
    if payload["kind"] == "PlanetAbandoned" {
        return serde_json::json!({"kind":"PlanetAbandoned", "coordinates":payload["abandonment"]["coordinates"], "release_at":payload["abandonment"]["release_at"]});
    }
    let fields: &[&str] = match payload["kind"].as_str() {
        Some("MoonFleetRedirected" | "MoonTargetLost") => &["mission", "coordinates", "due_at"],
        Some("MoonCreated" | "MoonDestroyed") => &["coordinates", "diameter_km"],
        Some("DevelopmentQueueCleared") => &["body", "item", "target_level", "reason", "cleared"],
        Some("MissileImpact") => &[
            "attacker",
            "origin",
            "target",
            "target_kind",
            "outcome",
            "sent",
            "intercepted",
            "penetrating",
            "destroyed",
        ],
        Some("Espionage") => &[
            "target",
            "resources",
            "fleet",
            "defenses",
            "counterespionage",
        ],
        Some("SpyContact") => &["origin", "target", "origin_kind", "target_kind", "detected"],
        Some("Delivered") => &[
            "origin",
            "target",
            "origin_kind",
            "target_kind",
            "origin_name",
            "target_name",
            "cargo",
        ],
        Some("Harvested") => &[
            "origin_coordinates",
            "origin_kind",
            "destination_coordinates",
            "target_kind",
            "cargo",
            "harvested",
            "ships",
        ],
        Some("Returned" | "Recalled" | "MissionFailed" | "Deployed") => &[
            "origin_coordinates",
            "origin_kind",
            "destination_coordinates",
            "target_kind",
            "cargo",
            "ships",
        ],
        Some("Combat") => &[
            "target",
            "target_name",
            "target_kind",
            "outcome",
            "loot",
            "debris",
            "mission",
            "moon_destruction",
        ],
        Some("ContactLost") => &["target", "target_kind", "own_lost_ships", "own_cargo_loss"],
        Some("Colonized" | "ColonizationFailed") => &["destination_coordinates", "reason"],
        _ => &[],
    };
    let mut preview = Map::new();
    for key in std::iter::once(&"kind").chain(fields.iter()) {
        if let Some(value) = payload.get(*key) {
            preview.insert((*key).to_owned(), value.clone());
        }
    }
    if payload["kind"] == "SpyContact"
        && let Some(sender) = payload["sender"]
            .as_str()
            .and_then(|value| uuid::Uuid::parse_str(value).ok())
    {
        preview.insert("sender".into(), Value::String(sender.to_string()));
    }
    // Historical payloads predate the current schema. Never expose malformed
    // Known resources to consumers that parse fixed-point values for display or
    // sorting; match the database's unknown-last metric semantics.
    if payload["kind"] == "Espionage"
        && payload["resources"]["visibility"] == "Known"
        && !["metal", "crystal", "deuterium"].iter().all(|key| {
            payload["resources"]["value"][key]
                .as_str()
                .is_some_and(|value| {
                    !value.is_empty()
                        && value.len() <= 19
                        && value.bytes().all(|byte| byte.is_ascii_digit())
                        && value.parse::<i64>().is_ok()
                })
        })
    {
        preview.insert(
            "resources".into(),
            serde_json::json!({"visibility":"Unknown"}),
        );
    }
    if payload["kind"] == "Combat"
        && let Some(participants) = payload["participants"].as_array()
    {
        preview.insert(
            "participants".into(),
            Value::Array(
                participants
                    .iter()
                    .map(|participant| {
                        let mut identity = Map::new();
                        for key in ["owner", "side"] {
                            if let Some(value) = participant.get(key) {
                                identity.insert(key.into(), value.clone());
                            }
                        }
                        Value::Object(identity)
                    })
                    .collect(),
            ),
        );
    }
    Value::Object(preview)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn empty_phalanx_preview_preserves_the_player_of_an_unnamed_planet() {
        let report = json!({"source": {}, "target": {}, "at": 1, "cost": "5000000000",
            "target_player_name": "Atlas", "rows": []});
        assert_eq!(
            report_preview(&json!({"kind": "Phalanx", "observation": {"report": report}})),
            json!({"kind": "Phalanx", "source": {}, "target": {}, "at": 1, "cost": "5000000000", "target_player_name": "Atlas"})
        );
    }

    #[test]
    fn spy_preview_only_identifies_the_sender_recorded_in_the_recipient_observation() {
        let sender = uuid::Uuid::from_u128(42);
        for detected in [true, false] {
            let payload = json!({"kind":"SpyContact", "detected":detected, "sender":sender, "probability_ppm":1000});
            assert_eq!(
                report_preview(&payload),
                json!({"kind":"SpyContact", "detected":detected, "sender":sender})
            );
        }
        for sender in [Value::Null, json!("unknown")] {
            assert_eq!(
                report_preview(&json!({"kind":"SpyContact", "sender":sender})),
                json!({"kind":"SpyContact"})
            );
        }
        assert_eq!(
            report_preview(&json!({"kind":"ContactLost", "sender":sender})),
            json!({"kind":"ContactLost"})
        );
    }

    #[test]
    fn delivered_preview_preserves_recorded_names_and_legacy_coordinates() {
        let mut payload = json!({"kind":"Delivered","origin":{"galaxy":1,"system":1,"position":1},"target":{"galaxy":1,"system":2,"position":3}});
        assert_eq!(report_preview(&payload), payload);
        payload["origin_name"] = json!("Old homeworld name");
        payload["target_name"] = json!("Trading colony");
        payload["origin_kind"] = json!("Planet");
        payload["target_kind"] = json!("Moon");
        assert_eq!(report_preview(&payload), payload);
    }

    #[test]
    fn harvest_preview_preserves_recorded_delta_and_does_not_invent_historical_amounts() {
        let legacy = json!({"kind":"Harvested","cargo":{"metal":"123000000","crystal":"45000000","deuterium":"6000000"}});
        assert_eq!(report_preview(&legacy), legacy);
        for metal in ["0", "9007199254740993"] {
            let mut current = legacy.clone();
            current["harvested"] = json!({"metal":metal,"crystal":"0","deuterium":"0"});
            assert_eq!(report_preview(&current), current);
        }
    }

    #[test]
    fn preserves_unknown_and_known_empty_observations_without_revealing_other_sections() {
        let payload = json!({"kind":"Espionage", "target":{"coordinates":{"galaxy":1,"system":2,"position":3}}, "resources":{"visibility":"Unknown"}, "fleet":{"visibility":"Known","value":[]}, "defenses":{"visibility":"Unknown"}, "research":{"visibility":"Known","value":{"WeaponsTechnology":9}}});
        let preview = report_preview(&payload);
        assert_eq!(preview["resources"], payload["resources"]);
        assert_eq!(preview["fleet"], payload["fleet"]);
        assert_eq!(preview["target"], payload["target"]);
        assert!(preview.get("research").is_none());
    }

    #[test]
    fn malformed_known_resources_are_unknown_before_client_sorting_and_rendering() {
        for key in ["metal", "crystal", "deuterium"] {
            for value in [
                json!("bad"),
                json!("NaN"),
                json!("9223372036854775808"),
                json!("9".repeat(140_000)),
                json!(12),
                json!(null),
                json!("-1"),
                json!(""),
            ] {
                let mut payload = json!({"kind":"Espionage","resources":{"visibility":"Known","value":{"metal":"0","crystal":"0","deuterium":"0"}}});
                payload["resources"]["value"][key] = value;
                assert_eq!(
                    report_preview(&payload)["resources"],
                    json!({"visibility":"Unknown"})
                );
                assert_eq!(
                    payload["resources"]["visibility"], "Known",
                    "projection must not mutate history"
                );
            }
        }
        let payload = json!({"kind":"Espionage","resources":{"visibility":"Known","value":{"metal":"9223372036854775807","crystal":"0","deuterium":"9007199254740993"}}});
        assert_eq!(report_preview(&payload), payload);
    }

    #[test]
    fn keeps_participant_sides_for_recipient_relative_outcomes_without_rosters() {
        let payload = json!({"kind":"Combat","outcome":"DefenderVictory","participants":[{"owner":"attacker","side":"Attacker","units":[{"count":"500"}],"technology":[9,9,9]},{"owner":"defender","side":"Defender","units":[]}]});
        assert_eq!(
            report_preview(&payload)["participants"],
            json!([{"owner":"attacker","side":"Attacker"},{"owner":"defender","side":"Defender"}])
        );
    }

    #[test]
    fn excludes_battle_rounds_and_preserves_exact_cargo_and_return_manifest() {
        let combat = json!({"kind":"Combat","outcome":"AttackerVictory","loot":{"metal":"9007199254740993123","crystal":"0","deuterium":"0"},"rounds":[{"private":"detail"}],"participants":[]});
        assert_eq!(
            report_preview(&combat),
            json!({"kind":"Combat","outcome":"AttackerVictory","loot":combat["loot"],"participants":[]})
        );
        let returned = json!({"kind":"Returned","ships":[{"ship_type":"EspionageProbe","count":"1"}],"cargo":{"metal":"0","crystal":"0","deuterium":"0"},"origin_coordinates":{"galaxy":1,"system":1,"position":5},"fleet":"internal"});
        let preview = report_preview(&returned);
        assert_eq!(preview["ships"], returned["ships"]);
        assert_eq!(
            preview["origin_coordinates"],
            returned["origin_coordinates"]
        );
        assert!(preview.get("fleet").is_none());
    }
    #[test]
    fn keeps_only_recipient_visible_historical_body_identity() {
        let payload = json!({"kind":"Combat","target":{"galaxy":1,"system":2,"position":3},"target_name":"Nova Roma","target_kind":"Planet"});
        assert_eq!(report_preview(&payload), payload);
        let restricted = json!({"kind":"ContactLost","target":payload["target"],"target_name":"Hidden","target_kind":"Moon"});
        assert_eq!(
            report_preview(&restricted),
            json!({"kind":"ContactLost","target":payload["target"],"target_kind":"Moon"})
        );
        let legacy = json!({"kind":"Combat","target":payload["target"]});
        assert_eq!(report_preview(&legacy), legacy);
    }
}

/// Derive a comparable resource investment from authorized historical observations.
/// Unknown sections and unsupported units remain unknown, including on old reports.
pub fn report_investment(
    payload: &Value,
    section: &str,
    rules: &orbit_engine::Ruleset,
) -> Option<String> {
    if payload["kind"] != "Espionage" || payload[section]["visibility"] != "Known" {
        return None;
    }
    let units = payload[section]["value"].as_array()?;
    let costs = &rules.artifact.progression.as_ref()?.unit_costs;
    let mut total = 0i128;
    for unit in units {
        let item: orbit_engine::ManufacturedItem =
            serde_json::from_value(unit["item"].clone()).ok()?;
        let count = unit["count"].as_str()?.parse::<i64>().ok()?;
        if count < 0 {
            return None;
        }
        let cost = costs.iter().find(|cost| cost.item == item)?;
        let value: i128 = cost.cost.values().into_iter().map(i128::from).sum();
        total = total.checked_add(value.checked_mul(i128::from(count))?)?;
    }
    Some(total.checked_mul(1_000_000)?.to_string())
}

#[cfg(test)]
mod investment_tests {
    use super::*;
    use orbit_engine::*;
    use serde_json::json;
    #[test]
    fn investment_uses_active_costs_and_preserves_unknown_and_known_empty() {
        let mut rules = (*Ruleset::mvp_fleets().unwrap()).clone();
        let item = rules.artifact.progression.as_ref().unwrap().unit_costs[0].item;
        rules.artifact.progression.as_mut().unwrap().unit_costs[0].cost = Resources::all(7);
        let payload = json!({"kind":"Espionage","fleet":{"visibility":"Known","value":[{"item":item,"count":"9007199254740993"}]},"defenses":{"visibility":"Known","value":[]}});
        assert_eq!(
            report_investment(&payload, "fleet", &crate::test_rules(&rules)),
            Some((9007199254740993i128 * 21 * 1_000_000).to_string())
        );
        assert_eq!(
            report_investment(&payload, "defenses", &crate::test_rules(&rules)),
            Some("0".into())
        );
        assert_eq!(
            report_investment(
                &json!({"kind":"Espionage","fleet":{"visibility":"Unknown"}}),
                "fleet",
                &crate::test_rules(&rules)
            ),
            None
        );
        assert_eq!(
            report_investment(
                &json!({"kind":"Combat"}),
                "fleet",
                &crate::test_rules(&rules)
            ),
            None
        );
    }
}
