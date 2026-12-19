//! Public background for reporters. Mechanics explain the stakes of an event;
//! only a newsroom source can establish that the event took place.
use super::*;
use orbit_application::{CatalogEntryView, ShipCombatStatistics};
use orbit_engine::{CatalogKey, ManufacturedItem, Ruleset};
use std::{collections::BTreeMap, sync::LazyLock};

static FIELD_NOTES: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../rules/reference/catalog-field-notes.json"
    ))
    .expect("shipped catalog field notes")
});

struct Topic {
    name: &'static str,
    aliases: &'static [&'static str],
    mechanic: &'static str,
    stakes: &'static str,
    source: &'static str,
}

const TOPICS: &[Topic] = &[
    Topic {
        name: "fleet combat",
        aliases: &[
            "ships",
            "fleet composition",
            "rapid fire",
            "counters",
            "battle",
            "fleet crash",
        ],
        mechanic: "Each round, units fire at targets. A rapid-fire factor N gives the shooter an (N−1)/N chance of another shot after hitting that target type. The next shot draws a target again.",
        stakes: "A screen full of a ship’s preferred targets can feed it extra shots. Mixed screens change those odds. Read a ship by name for its actual matchups; a factor is neither a damage multiplier nor a guaranteed kill count.",
        source: "crates/engine/src/combat.rs",
    },
    Topic {
        name: "resources and trade",
        aliases: &[
            "resources",
            "metal",
            "crystal",
            "deuterium",
            "economy",
            "energy",
            "mines",
            "trade",
            "ships for resources",
        ],
        mechanic: "Mines turn energy into production. Metal, crystal and deuterium are separate balances. Ship construction consumes resources; flights burn deuterium. Cargo capacity is shared with mission fuel.",
        stakes: "A pilot can afford a hull and still be short of fuel to fly it. Goods sitting on one world have to travel to pay a bill on another. A trade ad is an offer; a completed delivery needs a source.",
        source: "crates/engine/src/economy.rs",
    },
    Topic {
        name: "raids",
        aliases: &["raid", "raid loot", "plunder", "looting", "attack", "cargo"],
        mechanic: "With raiding active, a victorious attacker needs surviving cargo space to take resources. Plunder is capped at half of each resource stock in whole units and by the available carrying capacity.",
        stakes: "Winning the fight and making a profit are separate questions. Compare loot, lost hulls, fuel and salvage; the largest number in a combat report may belong to the losing side.",
        source: "crates/engine/src/raiding.rs",
    },
    Topic {
        name: "salvage",
        aliases: &[
            "debris",
            "debris field",
            "recycling",
            "harvest",
            "salvaging",
            "wreckage",
        ],
        mechanic: "Destroyed ships contribute a configured share of their build costs to debris. Cargo, mission fuel and destroyed defenses do not enter that pool. A Harvest launch requires a debris marker at its chosen coordinates. Galaxy hides a field below 300 units, but its marker can persist until Monday cleanup and while a fleet still references it. Recyclers collect only what remains there at arrival, up to their free capacity.",
        stakes: "Measure the gap between the field appearing and disappearing. A short gap can suggest prepared recyclers; the Galaxy marker does not identify a collector. Check the actual Harvested event for collection. A launch proves intent only.",
        source: "crates/engine/src/debris.rs",
    },
    Topic {
        name: "alliances and fighting",
        aliases: &[
            "alliance",
            "war",
            "alliance war",
            "acs",
            "group attack",
            "diplomacy",
            "recruitment",
        ],
        mechanic: "A formal war starts 24 hours after its public declaration and lasts up to 14 days. Search public war declarations for the opposing alliances and the announced dates. A single group attack can include neutral pilots.",
        stakes: "Identify who committed ships, who backed a threat and who merely signed a message. One skirmish can sour relations without either side having declared war.",
        source: "docs/operations/alliance-attacks.md",
    },
    Topic {
        name: "high scores",
        aliases: &[
            "scores",
            "standings",
            "rank",
            "rankings",
            "points",
            "rank movement",
        ],
        mechanic: "Scores price completed assets: structures, research, stationed units and surviving ships in flight. Unspent resources, fuel, and unfinished work do not count. Alliance totals aggregate the current members’ values.",
        stakes: "A pilot can move an entire fleet without losing its points. A fall in the standings can be a clue; a combat report or a second source is needed to attribute it to a particular battle.",
        source: "docs/architecture/high-scores.md",
    },
    Topic {
        name: "moonshots",
        aliases: &["moonshot", "moon creation", "moons", "moon chance"],
        mechanic: "On an eligible planet without a moon, a battle’s newly created metal and crystal debris gives one percentage point of moon chance per 100,000 whole units, capped at 20%. Deuterium debris and old fields do not raise this roll.",
        stakes: "Ships can be lost and the moon can fail to form. Ask whose hulls pay for the attempt, who keeps the debris, and what the seller owes after a miss.",
        source: "crates/engine/src/moons.rs",
    },
    Topic {
        name: "phalanx scans",
        aliases: &["phalanx", "scan", "phalanx usage", "lunar scans"],
        mechanic: "A Sensor Phalanx on an owned moon spends deuterium for a snapshot of traffic visible at an eligible foreign planet. A scan can expose fleet composition and arrival or return timing; certain movements stay hidden.",
        stakes: "Knowledge of a return time can let a rival time an interception. A scan is a dated observation, not continuous surveillance. Read SensorPhalanx for this catalog’s prerequisites and operating details.",
        source: "docs/architecture/sensor-phalanx.md",
    },
    Topic {
        name: "espionage",
        aliases: &["probes", "probe", "spying", "spy reports", "reconnaissance"],
        mechanic: "Espionage probes gather a snapshot. The number of probes and the technology matchup determine which layers of the target are visible. Counterespionage can expose the mission and trigger combat.",
        stakes: "An unknown fleet section is different from a known empty one. A report can age between the probe’s arrival and a raiding fleet’s arrival.",
        source: "crates/engine/src/encounter.rs",
    },
    Topic {
        name: "missile warfare",
        aliases: &[
            "ipm",
            "ipms",
            "missiles",
            "interplanetary missiles",
            "interceptors",
        ],
        mechanic: "Interplanetary missiles target planetary defenses; completed anti-ballistic missiles intercept incoming missiles at impact. Surviving missiles bypass shields. Defense losses from a missile strike are permanent.",
        stakes: "An attacker may spend missiles clearing a landing for a later fleet. Distinguish launched, intercepted and penetrating missiles, and treat a follow-up attack as speculation until it happens.",
        source: "docs/operations/missile-warfare.md",
    },
    Topic {
        name: "universe milestones",
        aliases: &[
            "universe progress",
            "milestones",
            "first",
            "shipyard",
            "progression",
            "firsts",
            "growth",
        ],
        mechanic: "Buildings, research and shipyard capacity unlock new options. A newly sighted hull can change the odds for a neighbor who previously had little reason to prepare for that matchup. A first recorded completion establishes a first for that class within the observation window.",
        stakes: "Look up the hull: whose usual defenses are vulnerable to it, and who has an answer? Use the observed coverage window; the milestone alone names neither its builder nor its first target.",
        source: "crates/storage-postgres/src/press_evidence/capture.rs",
    },
    Topic {
        name: "campaigns",
        aliases: &["season", "campaign", "seasonal endings", "seasonal reveals"],
        mechanic: "Public campaign reveals enter the newsroom as campaign_reveal observations when players learn about them. This reference contains no unreleased story or hidden trigger.",
        stakes: "A mystery the players are arguing over can be the whole story. Compare already revealed clues and attribute any theory to its source.",
        source: "crates/storage-postgres/src/press_evidence/campaign.rs",
    },
];

fn item_name(key: CatalogKey) -> String {
    match key {
        CatalogKey::Ship(id) => format!("{id:?}"),
        CatalogKey::Building(id) => format!("{id:?}"),
        CatalogKey::Research(id) => format!("{id:?}"),
        CatalogKey::Defense(id) => format!("{id:?}"),
        CatalogKey::Missile(id) => format!("{id:?}"),
    }
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

// Match whole names: Battlecruiser and Cruiser are different hulls. Players
// also write a multiword name with spaces or add a plural s.
fn phrase_length(query: &[String], needle: &str) -> Option<usize> {
    let mut phrase = String::new();
    for (index, word) in query.iter().enumerate() {
        phrase.push_str(word);
        if phrase == needle || phrase.strip_suffix('s') == Some(needle) {
            return Some(index + 1);
        }
        if !needle.starts_with(&phrase) {
            break;
        }
    }
    None
}

fn mentions(query: &[String], alias: &str) -> bool {
    let needle = words(alias).concat();
    (0..query.len()).any(|i| phrase_length(&query[i..], &needle).is_some())
}

fn catalog_matches<'a>(
    query: &[String],
    catalog: &'a [CatalogEntryView],
) -> Vec<&'a CatalogEntryView> {
    let mut found: Vec<&CatalogEntryView> = Vec::new();
    let mut i = 0;
    while i < query.len() {
        let hit = catalog
            .iter()
            .filter_map(|entry| {
                let name = item_name(entry.entry.key).to_ascii_lowercase();
                phrase_length(&query[i..], &name).map(|len| (entry, len))
            })
            .max_by_key(|(_, len)| *len);
        if let Some((entry, len)) = hit {
            if !found.iter().any(|v| v.entry.key == entry.entry.key) {
                found.push(entry);
            }
            i += len;
        } else {
            i += 1;
        }
    }
    found
}

fn combat_values(combat: &ShipCombatStatistics) -> Value {
    let displayed = |ticks: &str| {
        // Tick strings originate in combat_statistics. Decimal insertion keeps
        // even customized large values exact without a floating-point cast.
        let padded = format!("{ticks:0>6}");
        let (whole, fraction) = padded.split_at(padded.len() - 5);
        let fraction = fraction.trim_end_matches('0');
        if fraction.is_empty() {
            whole.to_owned()
        } else {
            format!("{whole}.{fraction}")
        }
    };
    json!({
        "base_attack":displayed(&combat.attack_ticks), "base_shields":displayed(&combat.shield_ticks),
        "base_hull":displayed(&combat.hull_ticks),
        "rapid_fire_against":combat.rapid_fire_against, "rapid_fire_from":combat.rapid_fire_from,
        "reading":"Against lists favorable targets; from lists enemy weapons with a rapid-fire advantage over this unit. Check fleet mix and research before calling a winner."
    })
}

fn cost([metal, crystal, deuterium]: &[String; 3]) -> Value {
    json!({"metal":metal,"crystal":crystal,"deuterium":deuterium})
}

fn catalog_entry(rules: &Ruleset, entry: CatalogEntryView) -> Value {
    let name = item_name(entry.entry.key);
    let mut result = json!({
        "topic":name, "field_note":FIELD_NOTES.get(&name), "catalog_key":entry.entry.key,
        "built_on":entry.entry.body_kinds, "prerequisites":entry.entry.requirements,
        "provenance":"This universe’s active player catalog and game field notes (crates/application/src/catalog_view.rs; rules/reference/catalog-field-notes.json)."
    });
    let unit = match entry.entry.key {
        CatalogKey::Ship(id) => Some(ManufacturedItem::Ship(id)),
        CatalogKey::Defense(id) => Some(ManufacturedItem::Defense(id)),
        CatalogKey::Missile(id) => Some(ManufacturedItem::Missile(id)),
        _ => None,
    };
    if let Some(price) = rules
        .artifact
        .progression
        .as_ref()
        .and_then(|r| r.unit_costs.iter().find(|u| Some(u.item) == unit))
    {
        result["build_cost"] = cost(&price.cost.values().map(|v| v.to_string()));
    }
    if let Some(ship) = entry.ship_statistics {
        if let Some(propulsion) = ship.propulsion {
            result["propulsion"] = json!(propulsion);
        }
        if let Some(combat) = ship.combat {
            result["combat"] = combat_values(&combat);
        }
    }
    if let Some(technical) = entry.technical_data {
        result["technical_facts"] = json!(technical.facts);
        if !technical.bonuses.is_empty() {
            result["bonuses"] = json!(technical.bonuses);
        }
        if let Some(combat) = technical.combat {
            result["combat"] = combat_values(&combat);
        }
    }
    result
}

fn mechanics(rules: &Ruleset, topic: &Topic) -> Value {
    let world = rules.artifact.world.as_ref();
    let settings = match topic.name {
        "fleet combat" => json!({"maximum_rounds":world.map(|w|w.combat.max_rounds)}),
        "salvage" => {
            json!({"ship_cost_to_debris_basis_points":world.map(|w|w.combat.ship_debris_bps),"deuterium_in_debris":world.map(|w|w.combat.deuterium_in_debris)})
        }
        "resources and trade" => json!({"universe_speed":rules.speed}),
        "raids" => json!({"raiding_enabled":world.is_some_and(|w|w.raiding.is_some())}),
        "alliances and fighting" => {
            json!({"attack_groups_enabled":orbit_engine::attack_groups_enabled(rules)})
        }
        "moonshots" => json!({"moon_creation_enabled":world.is_some_and(|w|w.moons)}),
        "phalanx scans" => json!({"phalanx_enabled":world.is_some_and(|w|w.phalanx.is_some())}),
        "missile warfare" => json!({"missiles_enabled":world.is_some_and(|w|w.missiles.is_some())}),
        _ => json!({}),
    };
    json!({"topic": topic.name,"mechanic":topic.mechanic,"why_it_matters":topic.stakes,"active_settings":settings,"provenance":topic.source})
}

fn search(rules: &Ruleset, query: &str) -> Result<Value, StoreError> {
    let catalog = orbit_application::catalog_view(rules)
        .map_err(|_| StoreError::CorruptData)?
        .into_iter()
        .filter(|r| r.entry.enabled)
        .collect::<Vec<_>>();
    let terms = words(query);
    let index = || json!({"topics":TOPICS.iter().map(|t|t.name).collect::<Vec<_>>(),"catalog":catalog.iter().map(|v|item_name(v.entry.key)).collect::<Vec<_>>()});
    if ["index", "help", "topics", "catalog"].contains(&terms.join(" ").as_str()) {
        return Ok(index());
    }
    let matches = catalog_matches(&terms, &catalog);
    if let [entry] = matches[..] {
        return Ok(catalog_entry(rules, entry.clone()));
    }
    let topics: Vec<_> = TOPICS
        .iter()
        .filter(|t| mentions(&terms, t.name) || t.aliases.iter().any(|a| mentions(&terms, a)))
        .collect();
    if matches.is_empty()
        && let [topic] = topics[..]
    {
        return Ok(mechanics(rules, topic));
    }
    if matches.is_empty() && topics.is_empty() {
        return Ok(json!({"no_match":query,"available":index()}));
    }
    Ok(
        json!({"choose_a_topic":matches.iter().map(|v|item_name(v.entry.key)).chain(topics.iter().map(|t|t.name.to_owned())).collect::<Vec<_>>()}),
    )
}

pub(super) async fn read(tx: &mut Tx<'_>, t: &Turn, args: &Value) -> Result<Value, StoreError> {
    let topic = tools::string(args, "topic", 160)?;
    let rules = crate::facts::rules(tx, UniverseId(t.universe)).await?;
    search(&rules, topic)
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbit_engine::{ShipType, UniverseProfile, standard_signup_rules};

    #[test]
    fn a_cruiser_story_gets_local_gates_and_matchups_in_both_directions() {
        let rules = standard_signup_rules(UniverseProfile::signup(2, 100).unwrap(), 3).unwrap();
        let mut artifact = rules.artifact.clone();
        let rapid = &mut artifact.world.as_mut().unwrap().combat.rapid_fire;
        rapid
            .iter_mut()
            .find(|r| {
                r.shooter == ManufacturedItem::Ship(ShipType::Cruiser)
                    && r.target == ManufacturedItem::Ship(ShipType::LightFighter)
            })
            .unwrap()
            .factor = 8;
        let rules = Ruleset::from_artifact(artifact, 3).unwrap();
        let entry = search(&rules, "What counters cruisers?").unwrap();
        assert_eq!(entry["topic"], "Cruiser");
        assert!(
            entry["field_note"]
                .as_str()
                .unwrap()
                .contains("fighter screens")
        );
        assert!(
            entry["prerequisites"]
                .as_array()
                .unwrap()
                .contains(&json!({"type":"BodyBuilding","building":"Shipyard","level":5}))
        );
        assert_eq!(entry["build_cost"]["metal"], "20000");
        assert_eq!(entry["combat"]["base_attack"], "400");
        let matchup =
            |unit: &str, factor: &str| json!({"unit":{"kind":"Ship","id":unit},"factor":factor});
        assert!(
            entry["combat"]["rapid_fire_against"]
                .as_array()
                .unwrap()
                .contains(&matchup("LightFighter", "8"))
        );
        assert!(
            entry["combat"]["rapid_fire_from"]
                .as_array()
                .unwrap()
                .contains(&matchup("Battlecruiser", "4"))
        );
        assert_eq!(
            search(&rules, "How fast is a battle cruiser?").unwrap()["topic"],
            "Battlecruiser"
        );
    }

    #[test]
    fn topics_are_discoverable_and_a_legacy_world_does_not_advertise_absent_ships() {
        let rules = Ruleset::mvp_raids().unwrap();
        let index = search(&rules, "index").unwrap();
        assert!(
            index["topics"]
                .as_array()
                .unwrap()
                .contains(&json!("moonshots"))
        );
        assert!(
            !index["catalog"]
                .as_array()
                .unwrap()
                .contains(&json!("Dreadnought"))
        );
        assert_eq!(search(&rules, "Dreadnought").unwrap()["available"], index);
        assert_eq!(
            search(&rules, "Why does a debris field matter?").unwrap()["topic"],
            "salvage"
        );
        assert_eq!(
            search(&rules, "How do moonshots work?").unwrap()["active_settings"]["moon_creation_enabled"],
            rules.artifact.world.as_ref().unwrap().moons
        );
    }
}
