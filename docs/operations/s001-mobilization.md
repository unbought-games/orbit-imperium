# S001 industrial mobilization

Migration 0094 installs no schedule. Retain Keel 0089 and newspaper history 0090–0092, then apply Ark 0093 and Mobilization 0094. Lighthouse is a separate release. Recheck the ledger before assigning it a version. Never apply the isolated topic ahead of an earlier migration. Use the integrated season binary on every process. The worker needs no separate service. Leave the opening beat at salvage.

## Calibrate before scheduling

Use the current epoch from `orbit opening status "$U"`. In the operator environment run the following read-only preview with the proposed number of satellite kits per wave.

```sh
orbit mobilization status "$U" "$E" "${KITS:?proposed kits per wave}"
```

Check that the epoch matches and schedule is null. Keep output private. Count humans and compare their eligible planets, free fields, last paid deadlines, stationed cargo capacity before fuel, order costs, local shortfalls and unit times in milliseconds. Only humans with a planet count. Human Sons qualify independently of the vote. A yard's value is the completed level's catalog cost in whole resources. Budget at most one level per unspent account. For each resource, `ready_cost_ceiling` sums the largest ready grant plus starter inputs per unspent account. This upper bound uses physical yard readiness before account restrictions. Allow for waiting jobs to finish and new arrivals. No resources are charged for the level. Technology and the speed setting stay unchanged.

The crew also covers missing inputs for the first quoted unit if the empire has no stationed Small or Large Cargo. The next step may be a facility on a new planet. This aid is recomputed at installation and recorded in the same receipt. The target must still be an owned planet, have room for the level, have an enabled factory and have both queues clear. Research may continue. Inspect the normal completed asset value after the edit.

The first volunteer order and the rebuilding order each have an independent ceiling of `maximum_per_wave`. Budget twice that quantity. Choose 1 through 100,000 kits. Size for the current shortfall, measured freight and real satellite times. Check the second attempt still fits the season. Compare against an empire without a large fleet. Stock is released locally by civilian depots. No reserve fleet is launched. Inputs are normal exposed planetary stock after release and the pilot must pay for and order the satellites. Excess and unused allowances do not carry over.

## Activate and verify

Only after approval and a healthy preview, record the current RFC3339 UTC instant and kit cap. The production window starts December 19, 2026 at 00:00 UTC inclusive and ends January 3, 2027 at 20:00 UTC exclusive. Do not backdate a new schedule. Keep the original instant and cap on retry. Repeating identical parameters is safe. A different clock or reserve is rejected. Neither a repeat nor a restart resumes a stopped schedule.

```sh
orbit mobilization schedule "$U" "$E" "${AT:?approved instant}" "${KITS:?approved kits}"
orbit mobilization status "$U" "$E"
```

Before opening, the log omits the chapter. Confirm the chapter opens for a human, including with Global off. The grant expires at January 3, 2027 20:00 UTC. On an actual claim, check the chosen planet, one field consumed, the new catalog times and the immutable receipt. Check the account has spent its grant. Do not test by granting on a live account.

Lighthouse calls `s001_order_supply` in the volunteer transaction with universe, epoch, attempt UUID, player, planet, rebuild flag, positive missing satellites after queued work, and server campaign time in milliseconds. A null result means no order. A non-null result is the first whole UTC hour at least one hour later. Only a distinct attempt after the first delivery can claim the rebuild. The worker drains due work first and rechecks ownership, gross energy, paid batches and materials at release. Look for `delivered_at` and `cargo` in status. A zero manifest is a settled order. Pending orders stay pending during a pause. No deliveries after the cutoff. Read planet and attempt together. Private receipts retain side at commitment, stock, source and time. A delivery does not certify subsequent use or survival.

## Hold and recover

```sh
orbit mobilization stop "$U" "$E"
orbit mobilization status "$U" "$E"
# Only following approval to restart
orbit mobilization resume "$U" "$E"
orbit mobilization advance "$U" "$E"
```

Stop blocks new grants, reservations and deliveries. Retrying a recorded attempt with the same player, planet and wave returns the original due time even during a hold or after expiry. This does not release stock or resume work. It leaves deadlines, completed levels, exposed stock, research and paid queues intact. Advance runs a scoped settlement pass. If work is pending, let normal workers settle it first. Check owner, active membership, vacation, bans and deletion status for withheld deliveries. Never replay a grant with a manual inventory edit.
