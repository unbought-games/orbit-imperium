use orbit_engine::*;
use uuid::Uuid;
fn capacity(origin: BattleOrigin, free_capacity: i64) -> LootCapacity {
    LootCapacity {
        owner: PlayerId(Uuid::from_u128(1)),
        origin,
        free_capacity,
    }
}
fn units(v: [i64; 3]) -> Resources {
    Resources::from_values(v.map(|n| n * SCALE))
}
#[test]
fn new_profile_is_explicit_and_keeps_wire_version() {
    let old = Ruleset::mvp_fleets().unwrap();
    let mut artifact = serde_json::to_value(&old.artifact).unwrap();
    artifact["id"] = "mvp-v1-slice-5".into();
    artifact["world"]["raiding"] = "oi-classic-five-pass-v1".into();
    let new = Ruleset::from_json(&serde_json::to_vec(&artifact).unwrap());
    assert!(new.is_ok(), "{new:?}");
    assert_eq!(new.unwrap().protocol(), 4);
    assert_eq!(old.artifact.id, "mvp-v1-slice-4");
}
#[test]
fn five_pass_goldens_preserve_unused_space_and_fractional_stock() {
    assert_eq!(
        raid_loot(units([12000, 2000, 0]), 6000 * SCALE).unwrap(),
        units([3500, 1000, 0])
    );
    assert_eq!(
        raid_loot(Resources::from_values([3_999_999, 0, 0]), 6000 * SCALE).unwrap(),
        units([1, 0, 0])
    );
    assert_eq!(
        raid_loot(units([12000, 2000, 9]), 0).unwrap(),
        Resources::default()
    );
    assert_eq!(
        raid_loot(units([10, 10, 10]), SCALE).unwrap(),
        units([0, 0, 1])
    );
}
#[test]
fn standard_upgrade_selects_six_pass_loot_without_reinterpreting_legacy_rules() {
    let legacy = Ruleset::mvp_raids().unwrap();
    let upgraded = upgrade_standard_rules(&legacy).unwrap();
    assert!(!raid_fills_remaining_metal(&legacy));
    assert!(raid_fills_remaining_metal(&upgraded));
    assert!(
        upgrade_standard_rules(&upgraded)
            .unwrap()
            .equivalent(&upgraded)
    );

    let stock = units([1_000_000, 0, 0]);
    let fleet = [capacity(
        BattleOrigin::Fleet(FleetId(Uuid::from_u128(1))),
        500_000 * SCALE,
    )];
    assert_eq!(
        raid_loot_for_fleets(stock, &fleet, raid_fills_remaining_metal(&legacy)).unwrap(),
        units([333_333, 0, 0])
    );
    assert_eq!(
        raid_loot_for_fleets(stock, &fleet, raid_fills_remaining_metal(&upgraded)).unwrap(),
        units([500_000, 0, 0])
    );
}
#[test]
fn pooled_allocation_uses_residual_capacity_and_canonical_ties() {
    let a = BattleOrigin::Fleet(FleetId(Uuid::from_u128(1)));
    let b = BattleOrigin::Fleet(FleetId(Uuid::from_u128(2)));
    assert_eq!(
        allocate_loot(
            units([2, 1, 0]),
            &[capacity(b, SCALE), capacity(a, 2 * SCALE)]
        )
        .unwrap(),
        vec![(a, units([1, 1, 0])), (b, units([1, 0, 0]))]
    );
    assert_eq!(
        allocate_loot(units([1, 0, 0]), &[capacity(b, SCALE), capacity(a, SCALE)]).unwrap(),
        vec![(a, units([1, 0, 0])), (b, units([0, 0, 0]))]
    );
    assert_eq!(
        allocate_loot(Resources::default(), &[capacity(a, 0)]).unwrap(),
        vec![(a, Resources::default())]
    );
    assert!(allocate_loot(units([1, 0, 0]), &[capacity(a, 0)]).is_err());
}
#[test]
fn loot_conservation_across_bounded_resource_and_capacity_grid() {
    for m in [0, 1, 2, 3, 17, 2000, 12000] {
        for c in [0, 1, 5, 2000] {
            for d in [0, 1, 21] {
                for f in [0, 1, 2, 3, 9, 6000, 20000] {
                    let stock = Resources::from_values([m * SCALE + 999999, c * SCALE, d * SCALE]);
                    let classic = raid_loot(stock, f * SCALE).unwrap();
                    let loot = raid_loot_with_policy(stock, f * SCALE, true).unwrap();
                    assert_eq!(
                        loot.values().iter().sum::<i64>(),
                        (m / 2 + c / 2 + d / 2).min(f) * SCALE
                    );
                    assert!(loot.metal >= classic.metal);
                    assert_eq!(loot.crystal, classic.crystal);
                    assert_eq!(loot.deuterium, classic.deuterium);
                    assert!(loot.values().iter().all(|v| v % SCALE == 0 && *v >= 0));
                    assert!(loot.values().iter().sum::<i64>() <= f * SCALE);
                    for (l, s) in loot.values().iter().zip(stock.values()) {
                        assert!(*l <= s / 2);
                    }
                    let a = BattleOrigin::Fleet(FleetId(Uuid::from_u128(1)));
                    let b = BattleOrigin::Fleet(FleetId(Uuid::from_u128(2)));
                    let out = allocate_loot(
                        loot,
                        &[capacity(a, f / 2 * SCALE), capacity(b, (f - f / 2) * SCALE)],
                    )
                    .unwrap();
                    for k in 0..3 {
                        assert_eq!(
                            out.iter().map(|(_, r)| r.values()[k]).sum::<i64>(),
                            loot.values()[k]
                        );
                    }
                    assert!(out[0].1.values().iter().sum::<i64>() <= f / 2 * SCALE);
                    assert!(out[1].1.values().iter().sum::<i64>() <= (f - f / 2) * SCALE);
                }
            }
        }
    }
}

#[test]
fn owner_precedes_origin_in_canonical_allocation_ties() {
    let first = BattleOrigin::Fleet(FleetId(Uuid::from_u128(2)));
    let second = BattleOrigin::Fleet(FleetId(Uuid::from_u128(1)));
    let a = LootCapacity {
        owner: PlayerId(Uuid::from_u128(1)),
        origin: first,
        free_capacity: SCALE,
    };
    let b = LootCapacity {
        owner: PlayerId(Uuid::from_u128(2)),
        origin: second,
        free_capacity: SCALE,
    };
    assert_eq!(
        allocate_loot(units([1, 0, 0]), &[b, a]).unwrap(),
        vec![(first, units([1, 0, 0])), (second, Resources::default())]
    );
}

#[test]
fn pooled_capacity_can_exceed_a_single_stock_range_without_overflow_or_extra_loot() {
    let whole_max = i64::MAX / SCALE * SCALE;
    let capacities: Vec<_> = (1..=3)
        .map(|n| LootCapacity {
            owner: PlayerId(uuid::Uuid::from_u128(n)),
            origin: BattleOrigin::Fleet(FleetId(uuid::Uuid::from_u128(n))),
            free_capacity: whole_max,
        })
        .collect();
    let stock = Resources::all(whole_max);
    let loot = raid_loot_for_fleets(stock, &capacities, false).unwrap();
    assert_eq!(loot, Resources::all(whole_max / (2 * SCALE) * SCALE));
    let shares = allocate_loot(loot, &capacities).unwrap();
    for index in 0..3 {
        assert_eq!(
            shares
                .iter()
                .map(|(_, r)| i128::from(r.values()[index]))
                .sum::<i128>(),
            i128::from(loot.values()[index])
        );
    }
    for (_, r) in shares {
        assert!(r.values().iter().map(|v| i128::from(*v)).sum::<i128>() <= i128::from(whole_max));
    }
}

#[test]
fn available_loot_has_no_single_fleet_capacity_ceiling() {
    let stock = Resources::all(i64::MAX);
    let expected = (i64::MAX / (2 * SCALE)) * SCALE;
    assert_eq!(
        available_raid_loot(stock).unwrap(),
        Resources::all(expected)
    );
    assert!(available_raid_loot(Resources::all(-1)).is_err());
}
