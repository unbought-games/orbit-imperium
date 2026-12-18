//! Refresh with make wiki-catalog. The web image builds without a Rust toolchain.
use orbit_application::catalog_view;
use orbit_engine::{CatalogKey, ManufacturedItem, UniverseProfile, standard_signup_rules};

fn main() {
    let profile = UniverseProfile::signup(1, 100).unwrap();
    let rules = standard_signup_rules(profile, 3).unwrap();
    let progression = rules.artifact.progression.as_ref().unwrap();
    let mut entries = catalog_view(&rules).unwrap();
    entries.retain(|item| item.entry.enabled);
    entries.sort_by_key(|item| item.entry.key);
    let pages: Vec<_> = entries
        .into_iter()
        .map(|entry| {
            let cost = match entry.entry.key {
                CatalogKey::Building(id) => rules.artifact.buildings[&id].base,
                CatalogKey::Research(id) => progression.research[&id].base,
                item => {
                    let unit = match item {
                        CatalogKey::Ship(id) => ManufacturedItem::Ship(id),
                        CatalogKey::Defense(id) => ManufacturedItem::Defense(id),
                        CatalogKey::Missile(id) => ManufacturedItem::Missile(id),
                        _ => unreachable!(),
                    };
                    progression
                        .unit_costs
                        .iter()
                        .find(|u| u.item == unit)
                        .unwrap()
                        .cost
                        .values()
                }
            };
            serde_json::json!({"entry":entry, "base":cost})
        })
        .collect();
    println!("{}", serde_json::to_string_pretty(&pages).unwrap());
}
