//! A combat report has separate origins for each attacking and holding fleet.
//! Combine forces by player only for conditions that refer to the whole player.
use orbit_engine::*;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub(in crate::achievements) struct Unit {
    pub item: ManufacturedItem,
    #[serde(with = "orbit_engine::decimal_wire")]
    pub count: i64,
}

#[derive(Deserialize)]
pub(in crate::achievements) struct Origin {
    pub origin: BattleOrigin,
    pub owner: PlayerId,
    pub side: BattleSide,
    pub units: Vec<Unit>,
}

pub(in crate::achievements) fn origins(value: &Value) -> Option<Vec<Origin>> {
    Vec::<Origin>::deserialize(value).ok()
}

pub(super) fn gun(item: DefenseId) -> bool {
    matches!(
        item,
        DefenseId::RocketLauncher
            | DefenseId::LightLaser
            | DefenseId::HeavyLaser
            | DefenseId::GaussCannon
            | DefenseId::IonCannon
            | DefenseId::PlasmaTurret
    )
}

#[derive(Default, Clone)]
pub(super) struct Forces {
    pub military: i64,
    pub ships: i64,
    pub guns: i64,
    pub defenses: i64,
    pub battleships: i64,
}

impl Forces {
    pub fn armed(&self) -> bool {
        self.ships > 0 || self.defenses > 0
    }
    pub fn sizable(&self) -> bool {
        self.military >= 100 || self.guns >= 100
    }
    pub fn add(&mut self, units: &[Unit]) {
        for u in units {
            match u.item {
                ManufacturedItem::Ship(k) => {
                    self.ships += u.count;
                    if super::is_military(k) {
                        self.military += u.count;
                    }
                    if k == ShipType::Battleship {
                        self.battleships += u.count;
                    }
                }
                ManufacturedItem::Defense(k) => {
                    self.defenses += u.count;
                    if gun(k) {
                        self.guns += u.count;
                    }
                }
                ManufacturedItem::Missile(_) => {}
            }
        }
    }
}

pub(super) fn totals(origins: &[Origin], side: BattleSide) -> Forces {
    let mut n = Forces::default();
    for p in origins.iter().filter(|p| p.side == side) {
        n.add(&p.units);
    }
    n
}

pub(super) fn by_player(origins: &[Origin], side: BattleSide) -> BTreeMap<PlayerId, Forces> {
    let mut by = BTreeMap::<PlayerId, Forces>::new();
    for p in origins.iter().filter(|p| p.side == side) {
        by.entry(p.owner).or_default().add(&p.units);
    }
    by
}

pub(super) fn has(units: &[Unit], ship: ShipType) -> bool {
    units
        .iter()
        .any(|u| u.item == ManufacturedItem::Ship(ship) && u.count > 0)
}

pub(super) fn sole_pair(entering: &[Unit], survivors: &[Unit]) -> bool {
    let mut n = Forces::default();
    n.add(entering);
    n.military >= 100
        && has(entering, ShipType::SmallCargo)
        && survivors.iter().filter(|u| u.count > 0).count() == 1
        && survivors
            .iter()
            .any(|u| u.count == 1 && u.item == ManufacturedItem::Ship(ShipType::SmallCargo))
}

pub(super) fn moonshot(losses: &[Origin], rules: &CombatRules) -> bool {
    let destroyed: Vec<_> = losses
        .iter()
        .map(|p| BattleCounts {
            owner: p.owner,
            origin: p.origin,
            side: p.side,
            units: p
                .units
                .iter()
                .filter(|u| u.item != ManufacturedItem::Ship(ShipType::SolarSatellite))
                .map(|u| (u.item, u.count))
                .collect(),
        })
        .collect();
    destroyed_ship_debris(&destroyed, rules).is_ok_and(|r| {
        let amount = i128::from(r.metal) + i128::from(r.crystal);
        (1_900_000 * i128::from(SCALE)..=2_100_000 * i128::from(SCALE)).contains(&amount)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ship(k: ShipType, count: i64) -> Unit {
        Unit {
            item: ManufacturedItem::Ship(k),
            count,
        }
    }
    fn losses(units: Vec<Unit>) -> Origin {
        Origin {
            side: BattleSide::Defender,
            owner: PlayerId::default(),
            origin: BattleOrigin::Stationed(BodyId::default()),
            units,
        }
    }

    #[test]
    fn sole_cargo_requires_100_military_at_contact_and_exactly_one_survivor() {
        use ShipType::*;
        let one = [ship(SmallCargo, 1)];
        assert!(sole_pair(
            &[
                ship(Dreadnought, 1),
                ship(LightFighter, 99),
                ship(SmallCargo, 2)
            ],
            &one
        ));
        assert!(!sole_pair(
            &[
                ship(LightFighter, 99),
                ship(SmallCargo, 20),
                ship(EspionageProbe, 1000)
            ],
            &one
        ));
        assert!(!sole_pair(
            &[ship(LightFighter, 100), ship(SmallCargo, 1)],
            &[ship(SmallCargo, 1), ship(ColonyShip, 1)]
        ));
        assert!(!sole_pair(&[ship(LightFighter, 100)], &one));
    }

    #[test]
    fn moonshot_uses_uncapped_current_universe_ship_debris_before_satellites() {
        let mut rules = CombatRules::selected();
        rules.ship_debris_bps = 5000;
        for (quantity, expected) in [
            (949, false),
            (950, true),
            (1000, true),
            (1050, true),
            (1051, false),
            (10_000, false),
        ] {
            let roster = [losses(vec![
                ship(ShipType::LightFighter, quantity),
                ship(ShipType::SolarSatellite, 50_000),
            ])];
            assert_eq!(moonshot(&roster, &rules), expected, "{quantity} fighters");
        }
        rules.ship_debris_bps = 3000;
        assert!(!moonshot(
            &[losses(vec![ship(ShipType::LightFighter, 1000)])],
            &rules
        ));
    }

    #[test]
    fn counting_guns_omits_domes_and_requires_a_full_threshold_of_one_category() {
        let mut force = Forces::default();
        force.add(&[Unit {
            item: ManufacturedItem::Defense(DefenseId::SmallShieldDome),
            count: 1,
        }]);
        assert!(force.armed());
        force.add(&[
            Unit {
                item: ManufacturedItem::Defense(DefenseId::RocketLauncher),
                count: 99,
            },
            ship(ShipType::Battleship, 99),
            ship(ShipType::SmallCargo, 500),
        ]);
        assert!(!force.sizable());
        force.add(&[Unit {
            item: ManufacturedItem::Defense(DefenseId::PlasmaTurret),
            count: 1,
        }]);
        assert!(force.sizable());
    }
}
