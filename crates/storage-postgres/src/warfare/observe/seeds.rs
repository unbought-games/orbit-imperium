//! Rehearse the same committed manifest with and without timely help.
//! Inputs here are synthetic equal-technology examples, never player data.
use super::*;
use BattleSide::{Attacker, Defender};
use ShipType::{Battlecruiser, Battleship, Cruiser, LargeCargo};

fn group(id: u128, side: BattleSide, manifest: &[(ShipType, i64)]) -> BattleParticipant {
    BattleParticipant {
        owner: PlayerId(Uuid::from_u128(id)),
        origin: if id == 2 {
            BattleOrigin::Stationed(BodyId(Uuid::from_u128(10)))
        } else {
            BattleOrigin::Fleet(FleetId(Uuid::from_u128(id)))
        },
        side,
        technology: [10; 3],
        units: manifest
            .iter()
            .map(|&(ship, n)| (ManufacturedItem::Ship(ship), n))
            .collect(),
    }
}

fn simulate(rules: &Ruleset, seed: u8, participants: Vec<BattleParticipant>) -> BattleResult {
    let encounter_id = InputId(Uuid::from_u128(20));
    let mut rng = RandomStream::new(
        &[seed; 32],
        UniverseId(Uuid::from_u128(1)),
        Epoch(Uuid::from_u128(2)),
        encounter_id,
        "battle",
    )
    .unwrap();
    let input = BattleInput {
        encounter_id,
        at: 0,
        target: BodyId(Uuid::from_u128(10)),
        participants,
        rules_hash: rules.hash.clone(),
    };
    resolve_battle(
        &input,
        &rules.artifact.world.as_ref().unwrap().combat,
        &mut rng,
    )
    .unwrap()
}

fn losses(battle: &BattleResult, owner: u128) -> i64 {
    battle
        .destroyed
        .iter()
        .filter(|g| g.owner == PlayerId(Uuid::from_u128(owner)))
        .flat_map(|g| &g.units)
        .map(|(_, n)| n)
        .sum()
}

#[test]
fn a_hold_saves_freighters_and_the_same_sortie_leaves_ash_exposed() {
    let rules = standard_signup_rules(UniverseProfile::signup(1, 100).unwrap(), 5).unwrap();
    let force = convoy_force(300, 0, true, &Value::Null).unwrap();
    assert_eq!((force.battleships, force.cruisers), (300, 150));
    let attack = group(
        1,
        Attacker,
        &[(Battleship, force.battleships), (Cruiser, force.cruisers)],
    );
    let home = group(2, Defender, &[(LargeCargo, 300)]);
    let hold = group(3, Defender, &[(Battlecruiser, 650)]);
    let hunters = group(1, Attacker, &[(Battleship, 1200), (Cruiser, 600)]);
    let full = group(2, Defender, &[(Battleship, 1200), (Cruiser, 600)]);
    let away = group(
        2,
        Defender,
        &[
            (Battleship, 1200 - force.battleships),
            (Cruiser, 600 - force.cruisers),
        ],
    );
    for seed in [1, 2, 3] {
        let exposed = simulate(&rules, seed, vec![attack.clone(), home.clone()]);
        assert_eq!(losses(&exposed, 2), 300);
        let saved = simulate(
            &rules,
            seed,
            vec![attack.clone(), home.clone(), hold.clone()],
        );
        assert!(losses(&saved, 2) < 150);
        assert!(losses(&saved, 1) > losses(&exposed, 1));
        let at_home = simulate(&rules, seed, vec![hunters.clone(), full.clone()]);
        let deployed = simulate(&rules, seed, vec![hunters.clone(), away.clone()]);
        assert!(losses(&deployed, 1) + 100 < losses(&at_home, 1));
        eprintln!(
            "seed {seed}: freighters lost alone/held 300/{}, hunter losses at Ash full/away {}/{}",
            losses(&saved, 2),
            losses(&at_home, 1),
            losses(&deployed, 1)
        );
        let ember = simulate(
            &rules,
            seed,
            vec![
                group(1, Attacker, &[(Battleship, 80)]),
                group(3, Attacker, &[(Battleship, 80)]),
                group(2, Defender, &[(Battleship, 24), (Cruiser, 48)]),
            ],
        );
        assert_eq!(ember.outcome, BattleOutcome::AttackerVictory);
    }
}
