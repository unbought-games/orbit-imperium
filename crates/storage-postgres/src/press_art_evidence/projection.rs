use super::*;
use orbit_engine::{Coordinates, SCALE, ShipType};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const SHIPS: &[(ShipType, &str, &str)] = &[
    (ShipType::SmallCargo, "small-cargo", "Small Cargo"),
    (ShipType::LargeCargo, "large-cargo", "Large Cargo"),
    (ShipType::LightFighter, "light-fighter", "Light Fighter"),
    (ShipType::HeavyFighter, "heavy-fighter", "Heavy Fighter"),
    (
        ShipType::EspionageProbe,
        "espionage-probe",
        "Espionage Probe",
    ),
    (ShipType::Cruiser, "cruiser", "Cruiser"),
    (ShipType::Battleship, "battleship", "Battleship"),
    (ShipType::Battlecruiser, "battlecruiser", "Battlecruiser"),
    (ShipType::Bomber, "bomber", "Bomber"),
    (ShipType::Destroyer, "destroyer", "Destroyer"),
    (ShipType::Dreadnought, "dreadnought", "Dreadnought"),
    (ShipType::Recycler, "recycler", "Recycler"),
    (ShipType::ColonyShip, "colony-ship", "Colony Ship"),
    (
        ShipType::SolarSatellite,
        "solar-satellite",
        "Solar Satellite",
    ),
];

pub(super) fn mentions(article: &Clipping, name: &str) -> bool {
    let words = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let name = words(name);
    !name.is_empty()
        && [&article.headline, &article.dek, &article.body]
            .into_iter()
            .any(|s| words(s).windows(name.len()).any(|w| w == name))
}

#[derive(Default)]
pub(super) struct VisualEvidence {
    pub facts: Vec<PressArtFact>,
    pub ships: BTreeSet<ShipType>,
    pub players: BTreeMap<Uuid, String>,
    pub alliances: BTreeMap<Uuid, BTreeSet<String>>,
    pub bodies: BTreeMap<Uuid, BodyVisual>,
    pub debris: BTreeSet<&'static str>,
    pub redacted_fleet: bool,
}
pub(super) struct BodyVisual {
    pub moon: bool,
    pub name: String,
    pub position: u32,
    pub art_slot: Option<u64>,
    pub removed: bool,
}

fn id(v: &Value) -> Option<Uuid> {
    v.as_str()?.parse().ok()
}
fn count(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.parse().ok())
}
pub(super) fn per_ship(units: &Value) -> BTreeMap<ShipType, u128> {
    let mut totals = BTreeMap::new();
    for unit in units.as_array().into_iter().flatten() {
        let item = &unit["item"];
        let ship = if item["kind"] == "Ship" {
            &item["id"]
        } else if item.is_null() {
            &unit["ship_type"]
        } else {
            continue;
        };
        if let Ok(ship) = serde_json::from_value::<ShipType>(ship.clone())
            && let Some(n) = count(&unit["count"]).filter(|n| *n > 0)
        {
            *totals.entry(ship).or_default() += u128::from(n);
        }
    }
    totals
}

impl VisualEvidence {
    fn fact(&mut self, source: &str, at: i64, detail: String) {
        self.facts.push(PressArtFact {
            source: source.into(),
            observed_at: at,
            detail,
        });
    }
    fn identity(&mut self, v: &Value) {
        if let (Some(player), Some(name)) = (id(&v["player"]), v["username"].as_str()) {
            self.players.insert(player, name.into());
        }
        if let Some(alliance) = id(&v["alliance"]) {
            let names = self.alliances.entry(alliance).or_default();
            for key in ["alliance_name", "alliance_tag"] {
                if let Some(name) = v[key].as_str() {
                    names.insert(name.into());
                }
            }
            if v["player"].is_null() {
                for key in ["name", "tag"] {
                    if let Some(name) = v[key].as_str() {
                        names.insert(name.into());
                    }
                }
            }
        }
    }
    pub fn signed_byline(&mut self, byline: &Value, _at: i64) {
        if let (Some(player), Some(name)) = (id(&byline["player"]), byline["name"].as_str()) {
            self.players.insert(player, name.to_owned());
        }
        self.identity(byline);
    }
    /// Archive debris values are whole units; recipient reports use micro-units.
    fn resources(&mut self, source: &str, at: i64, field: &str, v: &Value, scale: u64) {
        if !v.is_object() {
            return;
        }
        let mut total = 0u128;
        let mut parts = Vec::new();
        for name in ["metal", "crystal", "deuterium"] {
            if let Some(n) = count(&v[name]) {
                total += u128::from(n);
                let whole = n / scale;
                let fraction = n % scale;
                let amount = if fraction == 0 {
                    whole.to_string()
                } else {
                    format!("{whole}.{fraction:06}")
                        .trim_end_matches('0')
                        .to_owned()
                };
                parts.push(format!("{amount} {name}"));
            }
        }
        if parts.is_empty() {
            return;
        }
        let size = total / u128::from(scale);
        if field.contains("debris") && size > 0 {
            self.debris.insert(if size < 10_000 {
                "small"
            } else if size < 1_000_000 {
                "medium"
            } else {
                "large"
            });
        }
        self.fact(
            source,
            at,
            format!("{field} (resource units): {}", parts.join(", ")),
        );
    }

    pub fn observation(&mut self, kind: &str, at: i64, v: &Value) {
        let source = format!("Public observation ({kind})");
        self.identity(v);
        let coords = serde_json::from_value::<Coordinates>(v["coordinates"].clone()).ok();
        if let Some(c) = coords {
            self.fact(
                &source,
                at,
                format!(
                    "Observed coordinates [{}:{}:{}]",
                    c.galaxy, c.system, c.position
                ),
            );
        }
        if let Some(c) = coords
            && let Some(body) = id(&v["body"]).or_else(|| id(&v["moon"]))
        {
            let moon = !v["moon"].is_null() || !v["parent"].is_null();
            let name = v["name"]
                .as_str()
                .filter(|n| !n.is_empty())
                .unwrap_or(if moon { "Moon" } else { "Planet" })
                .to_owned();
            self.bodies.insert(
                body,
                BodyVisual {
                    moon,
                    name,
                    position: c.position,
                    art_slot: v["art_slot"].as_u64(),
                    removed: kind.ends_with("disappeared"),
                },
            );
        }
        if let Some(n) = count(&v["diameter_km"]) {
            self.fact(&source, at, format!("Moon diameter {n} km"));
        }
        if let Ok(ship) = serde_json::from_value::<ShipType>(v["ship"].clone()) {
            self.ships.insert(ship);
            self.fact(&source, at, format!("Ship class recorded: {ship:?}"));
        }
        for (key, label) in [
            ("before", "Field debris before change"),
            ("after", "Field debris after change"),
            ("field", "Observed field debris"),
        ] {
            self.resources(&source, at, label, &v[key], 1);
        }
        if kind == "debris_disappeared" {
            self.fact(
                &source,
                at,
                "Debris field no longer visible in Galaxy after this observation".into(),
            );
        }
    }
    pub fn attachment(&mut self, a: &PressAttachment) {
        let p = &a.payload;
        let kind = p["kind"].as_str().unwrap_or("Report");
        let source = format!("Submitted {kind} attachment");
        let at = a.observed_at;
        for key in [
            "target",
            "coordinates",
            "origin_coordinates",
            "destination_coordinates",
        ] {
            let raw = if p[key].get("coordinates").is_some() {
                &p[key]["coordinates"]
            } else {
                &p[key]
            };
            if let Ok(c) = serde_json::from_value::<Coordinates>(raw.clone()) {
                self.fact(
                    &source,
                    at,
                    format!(
                        "{key} coordinates [{}:{}:{}]",
                        c.galaxy, c.system, c.position
                    ),
                );
            }
        }
        for key in ["debris", "harvested", "loot"] {
            self.resources(&source, at, key, &p[key], SCALE as u64);
        }
        if let Some(n) = count(&p["moon_creation"]["diameter_km"])
            .or_else(|| count(&p["moon_destruction"]["diameter_km"]))
        {
            self.fact(&source, at, format!("Moon diameter {n} km"));
        }
        if let Some(n) = count(&p["diameter_km"]) {
            let subject = match kind {
                "Colonized" => "Planet",
                "MoonCreated" | "MoonDestroyed" => "Moon",
                _ => "Reported body",
            };
            self.fact(&source, at, format!("{subject} diameter {n} km"));
        }
        match kind {
            "Combat" => {
                self.redacted_fleet = true;
                for (key, phase) in [
                    ("participants", "initial fleet"),
                    ("survivors", "surviving fleet"),
                    ("permanent_losses", "permanent losses"),
                ] {
                    let mut sides: BTreeMap<String, BTreeMap<ShipType, u128>> = BTreeMap::new();
                    for row in p[key].as_array().into_iter().flatten() {
                        let side = match row["side"].as_str() {
                            Some("Attacker") => "Attacker",
                            Some("Defender") => "Defender",
                            _ => "Reported",
                        };
                        // Survivors/losses may omit the side; match only the attachment's localized origin.
                        let side = if side == "Reported" {
                            p["participants"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .find(|v| !row["origin"].is_null() && row["origin"] == v["origin"])
                                .and_then(|v| v["side"].as_str())
                                .filter(|s| matches!(*s, "Attacker" | "Defender"))
                                .unwrap_or(side)
                        } else {
                            side
                        };
                        for (ship, n) in per_ship(&row["units"]) {
                            *sides
                                .entry(side.into())
                                .or_default()
                                .entry(ship)
                                .or_default() += n;
                        }
                    }
                    for (side, ships) in sides {
                        self.ship_counts(&source, at, &format!("{side} {phase}"), ships);
                    }
                }
            }
            "ContactLost" => {
                self.redacted_fleet = true;
                self.ship_counts(
                    &source,
                    at,
                    "Own lost ships",
                    per_ship(&p["own_lost_ships"]),
                );
            }
            "Espionage" if p["fleet"]["visibility"] == "Known" => {
                self.redacted_fleet = true;
                self.ship_counts(
                    &source,
                    at,
                    "Observed ships",
                    per_ship(&p["fleet"]["value"]),
                );
            }
            _ => {}
        }
    }
    fn ship_counts(&mut self, source: &str, at: i64, phase: &str, ships: BTreeMap<ShipType, u128>) {
        for (ship, count) in ships {
            self.ships.insert(ship);
            self.fact(source, at, format!("{phase}: {count} {ship:?} ships"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reports_keep_initial_and_surviving_counts_separate_and_convert_resource_units_once() {
        let participant = |origin, n| json!({"origin":{"Fleet":origin},"side":"Attacker","units":[{"item":{"kind":"Ship","id":"Cruiser"},"count":n}]});
        let mut v = VisualEvidence::default();
        v.attachment(&PressAttachment{observed_at:900,payload:json!({"kind":"Combat",
            "participants":[participant("participant-1","12"),participant("participant-2","5")],
            "survivors":[participant("participant-1","7")],"debris":{"metal":"3000001000000","crystal":"2500000","deuterium":"0"}})});
        v.observation(
            "debris_appeared",
            901,
            &json!({"after":{"metal":"548","crystal":"0","deuterium":"0"}}),
        );
        let details = v
            .facts
            .iter()
            .map(|f| f.detail.as_str())
            .collect::<Vec<_>>();
        assert!(details.contains(&"Attacker initial fleet: 17 Cruiser ships"));
        assert!(details.contains(&"Attacker surviving fleet: 7 Cruiser ships"));
        assert!(
            details.contains(&"debris (resource units): 3000001 metal, 2.5 crystal, 0 deuterium")
        );
        assert!(details.contains(
            &"Field debris after change (resource units): 548 metal, 0 crystal, 0 deuterium"
        ));
        assert!(v.players.is_empty());
        assert_eq!(v.debris, BTreeSet::from(["large", "small"]));
    }
    #[test]
    fn a_named_colony_is_not_a_named_pilot() {
        let mut v = VisualEvidence::default();
        v.observation("planet_appeared",1,&json!({"body":Uuid::new_v4(),"player":Uuid::new_v4(),"name":"Sam","coordinates":{"galaxy":1,"system":1,"position":2}}));
        assert!(v.players.is_empty());
        assert_eq!(v.bodies.len(), 1);
    }
}
