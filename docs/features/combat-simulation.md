# Combat simulation

**Combat Simulator** is available from Fleet & intelligence navigation for every
protocol-4 player, including players with no espionage reports. This standalone
setup uses the same editable form and simulation endpoint. Defender forces and
technology default to zero when unknown. Running the simulation replaces cleared
fields with zero while preserving entered values. No target, observation time or
resource intel is fabricated. It has no attack draft
without an observed target.

An explicit **Simulate combat** action opens an editable draft from the player's
report-visible espionage snapshot. Forces and combat technology retain their
observation time; no target lookup occurs. Known empty sections mean zero, while
unknown sections default to zero and remain labeled as unobserved assumptions.
Edits are separate from report facts. Own technology defaults come from the existing game view; attacking ship counts start at zero. The selected
planet's stationed inventory appears beside each attacker ship input as a live
reference, without restricting hypothetical counts.

The authenticated, CSRF-protected `POST /v1/universes/{universe}/combat-simulation`
endpoint accepts a bound context and two hypothetical forces. It validates the
binding/epoch, takes combat rules from that universe's current rules artifact,
and invokes `orbit_engine::resolve_battle` ten times. Fresh simulation randomness
has no connection to the universe's secret random stream. It does not admit a
command, mutate gameplay, consult target facts, or return player/body identifiers
from a battle. It is available to every protocol-4 player.

The interactive service supports 20,000 total units and technology 0–100,
with two CPU workers and no unbounded queue. Excess values are rejected, never
clamped. Empty known defenses are supported. Results are sample outcomes and mean
attacker losses alongside survivors, and defender survivors before repairs.
They exclude missiles, repair rolls and debris recovery. For each battle sample,
the server uses the universe's ship capacities and the same `payload_capacity`
and `raid_loot` functions as actual attacks. Only attacker victories can loot;
draws, defeats, mutual destruction and zero capacity yield zero. The UI aggregates
those samples into average/range cargo capacity and estimated resource haul,
including losing samples. It never calculates loot from an average fleet.

Only report-observed resource amounts are submitted; missing observations remain
unknown and yield no loot estimate. The report time/age remains visible and no
resource production or spending is forecast. Raiding-disabled universes return no
loot estimate. The estimate assumes empty arrival cargo and uses whole-unit,
loot allocation capped at half the observed stock of each resource. Universes
with the six-pass raid rule fill remaining space with eligible metal after the
classic five passes.
Launch fuel is paid up front; surviving arrival capacity has no fuel deduction.
Fuel cost and launch feasibility are not computed, so the estimate is gross loot,
not profit or a guarantee. Resource values retain exact micro-unit arithmetic and
are displayed with canonical resource icons, rounded down to whole units. Scope
changes or input edits invalidate results. Large actual fleets can be explored only by explicitly editing the scenario, not by quietly
scaling down a report.

Results precede report-based attack planning, with Prepare attack as the final
action. Outcome counts are separated into responsive cards; detailed simulation,
loot and Dispatch assumptions are available in optional help. Report time/age,
unknown-resource status, stale inventory and server eligibility errors remain
visible where relevant. Authoritative Dispatch review remains required.

## Large-fleet measurements

The opt-in Rust measurements run a full battle report and a ten-sample simulator
request at the 20,000-unit boundary. Run them serially in release mode:

```sh
cargo test --release --locked -p orbit-application --lib at_simulation_limit -- --ignored --test-threads=1 --nocapture
```

On an Apple M2 Pro, using the standard rules and a fixed seed, 10,000 Light
Fighters per side fought six rounds in 7 ms (68 ms for ten samples). For 19,000
Dreadnoughts against 1,000 Solar Satellites, the first battle fired 23,645,300
attacker shots in 0.52 s (5.24 s for ten samples). The tests check the original
random-stream cursors and combat outcomes. Timing varies by machine and fleet
composition.

## Community simulator investigation

On 2026-10-25, the published Orbit Combat Desk page and its `app.mjs` module at
https://orbit-combat-desk.brian-making-things.chatgpt.site/ were inspected. Its
form creates defender values as zero, reads only attacker technology from local
storage, and has no URL/message/file import handler. Its page explicitly says
its OGame-style model may differ from Orbit Imperium. An ordinary external link
would lose the report data, and undocumented URL parameters would not work.
The native integration therefore reuses the game's combat implementation rather
than copying or modifying that independently owned simulator.

Coverage includes pure visibility/mapping and input validation tests, Rust engine
reuse with custom rule statistics, an authenticated HTTP integration test, and
fixture browser tests covering prefill, automatic zero defaults, cleared fields
on submission, request contents, result invalidation, mobile widths and
Escape/focus restoration.

Allied contingents can be added to either side with separately entered technology
and mobile ships. The 20,000-unit limit applies to all forces combined. Results
combine surviving unit counts only after resolving each contingent with its own
stats. Changing or removing a contingent invalidates previous results; report
attack planning still dispatches the primary attacking fleet only.

## Owned-world defender imports and debris

**Replace defender from current planet/moon** explicitly replaces the primary
defender's research, defenses and ships from the authenticated owned-world view.
**Include stationed ships** is off by default; without it, all defender ship
counts are explicitly set to zero. Attacker and allied drafts remain independent.
The source world, snapshot time and ship inclusion choice stay visible. Imported
values are user draft inputs: changing world, receiving a new snapshot or editing
research does not refresh them. Import again to replace the draft. Missing or
stale owned data disables import; complete sparse research/inventory collections
retain their normal zero semantics. Unsupported included forces block import,
and oversized forces remain exact so normal simulation limits can reject them.
Moons use their own inventories and the owner's research, never their parent's
inventory or private enemy data.

Replacing a report defender removes report resource observations from the
hypothetical battle. **Replace defender from report** restores report defaults
and their unknown boundaries. Report coordinates remain the attack-planning
destination; importing your own world never changes that destination or bypasses
Dispatch validation.

Each `SimulationSample.debris` contains newly generated micro-resources computed
by `destroyed_ship_debris`, the same function used by live encounter settlement.
It aggregates destroyed ship construction costs across all participants before
rounding with the active ship debris percentage and deuterium setting. The active
engine excludes defenses, cargo and fuel; defense repair rolls cannot alter that
pool. The simulator does not add existing debris, roll moon creation, collect
resources or change live rules. The UI derives per-resource averages and ranges
from all samples, including non-wins and zero outcomes, using exact integer sums.
