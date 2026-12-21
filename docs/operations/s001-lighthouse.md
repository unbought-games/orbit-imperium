# Andromeda · Red Anchorage and the Lighthouse

Apply the season migrations through Keel 0089, the newspaper 0090–0092, Ark 0093 and Mobilization 0094 before Lighthouse 0095. Check the installed ledger and checksums, then test the populated upgrade and a fresh installation. No migration starts the encounter. Run the same approved image for the server, worker and operator. Keep the opening on salvage. Use the normal production change and deployment locks.

## Before scheduling

Check the approved universe, epoch, current rules, shipyard grants and schedules. Require the published draw to match the original site, bill, commitment and terms in the Mission Log’s saved launch record. Require open freight. Check the Bell and existing Graviton and Dreadnought owners without resetting anything.

```sh
E=$(orbit opening status "${U:?season universe}" | jq -er .epoch)
orbit opening-bell status --universe "$U" --epoch "$E"
orbit ark verify "$U" "$E"
orbit keel status "$U" "$E"
orbit mobilization status "$U" "$E"
orbit lighthouse status "$U" "$E"
```

Keep operational output private. A missing schedule is a null schedule in the status object. If a schedule exists, verify its original parameters and status. Never replace it, restart a stopped watch or add to deployed stock.

## Rehearse on disposable data

Read the season profile and current fleets through the private reporting path. Count each stationed or flying ship once. Check vacation, blocks, alliance membership, real capacity, queued work, flight commitments, cargo, gross power, the last eligible docking time and the daily production budget. Check the available slots again just before activation.

Use an external file containing a serialized Ruleset with its own hash. Each input line has arrays of attackers and defenders with one object per participant, and an integer named seeds. Each participant has tech in weapons, shielding, armour order, a ships map and an optional defenses map. Use the first defender for the planet and the rest for Holds. The older array notation uses a single attacker followed by defenders. The sample file is synthetic. Do not commit live inputs or a deployment manifest.

```sh
cargo run --release -p orbit-engine --example lighthouse -- "$PROFILE" < "$CASES" > "$RESULTS"
cargo run --release -p orbit-engine --example lighthouse < docs/operations/s001-lighthouse.jsonl
cargo run --release -p orbit-engine --example lighthouse -- timeline
```

Each output line records the seed, outcome, rounds, gross construction losses for each side and ordinary ship debris. The synthetic timeline only illustrates the build clock. Check individual origins, supplies, paid queues and technology in the actual profile. Test solo and paired attacks with growth, screens and additional heavy hulls, then try three coordinated crews, late recalls, repeated attacks using only survivors, and committed Holds. Use at least 100 seeds for marginal fights. Check whether ship construction and paid flight fuel leave enough resources and time for recovery and transport. Never promise a victory, field size or delivery.

The operator plan is a private JSON object. Its ships map contains only positive whole counts of mobile combat hulls for Red Anchorage. Its patrol value sets the separate Last Light patrol in battleships, with half as many cruisers rounded down. Last Light also gets 1,600 probes, eight Large Cargos and 800,000 deuterium. Rehearse those exact inventories. Check the main force independently of the smaller watch, and test the watch against a real eligible builder with and without allied support. The game never rescales either fleet, replaces losses or orders an automatic merger.

## Open and verify

Record a real future RFC3339 UTC start and later end in the remaining campaign, ending no later than December 31, 2026 at 00:00 UTC, exclusive. Record the exact private plan and reuse all three on retry. Use a start that leaves time for several shifts of players to scout, build and coordinate. The game worker stages once at or after the start, when earlier ordered work has settled.

```sh
orbit lighthouse schedule "$U" "$E" "${START:?}" "${END:?}" "${PLAN_JSON:?}"
orbit lighthouse status "$U" "$E"
```

Read the new base and outpost coordinates from status. Compare inventory, scouts, resources and actual flights with the plan. No probes, cargo ships or defenses belong at Red Anchorage. Confirm both sites in Galaxy and the briefing without a scout report. Check a legal report and simulator handoff on fixtures. Never issue a player command in production to test the encounter.

An eligible builder can volunteer or begin a paid satellite batch that reaches the energy threshold. The worker requests ordinary paid scans at ten-minute intervals. It uses normal admission and tries to reach the array before the projected completion. Ineligible targets, an existing raid, insufficient ships, fuel or time can prevent a launch. The pilot chooses whether to publish an impact time. Only defeating a designated watch strike can earn the defense event. An attack at Red Anchorage cannot earn it.

Check committed battle receipts and individual participation separately from the surviving public field. Harvest credit uses the actual collected quantity and field generation. The private report and return do not show an installation. Verify a separate Keel transport, any loss at the dock and installation at a later shift. Do not infer which wreck supplied a fungible donation.

## Interruption and recovery

If a command disconnects, inspect status and the existing operator receipt before retrying. An identical schedule replay is safe while enabled. Use the normal worker. For a reviewed recovery pass or a terminal emergency stop use the appropriate command below.

```sh
orbit lighthouse advance "$U" "$E"
orbit lighthouse stop "$U" "$E"
```

Stop closes the watch and new watch orders. Verify inactive status. Ordinary ships, accepted orders, battles, debris, reports and receipts survive stop and expiry. Never rewrite the ledger or replenish the formation.
