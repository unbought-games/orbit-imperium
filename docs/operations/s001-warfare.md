# Andromeda · Sons fleet orders

Migration 0087 follows recruitment (0086). An upgrade starts no orders. Keep
the opening beat on salvage. Recruitment, its two appointments, the original
characters and the Sunday tenders run independently. Do not change their
clocks, credentials or player orders.

## Start once

Use the deployed CLI under the production change and deployment lock. Keep
its output private. Use fail-fast handling including pipe failures. Verify
the serving universe, current epoch, salvage beat and installation, both
actors, recruiter ownership of Vigil and the Bell, Sensor Phalanx and the
recruiter's alliance. Check Monday's second appointment against its own
clock. Investigate missing prerequisites or a stopped schedule before proceeding.

```sh
set -euo pipefail
E=$(orbit opening status "${U:?universe UUID}" | jq -er '.epoch')
orbit opening status "$U"
orbit opening-bell status --universe "$U" --epoch "$E"
orbit opening-salvage status --universe "$U" --epoch "$E"
orbit recruitment status "$U" "$E"
orbit warfare status "$U" "$E"
```

Honor an existing schedule. Only for a null schedule, record the current
UTC time and launch cutoff privately before scheduling. Use the original
pair on retries, even after a timeout. A stopped schedule cannot restart.

```sh
START=$(date -u +%Y-%m-%dT%H:%M:%SZ)
END=2027-01-03T20:00:00Z
printf '%s %s\n' "$START" "$END"
orbit warfare schedule "$U" "$E" "$START" "$END"
orbit warfare status "$U" "$E"
```

## Read the first pass

Verify active, then schedule.installed_at, relief, vigil_at and depots with
actual positions. The world edit waits for earlier inputs. Ash takes the first
free slot and houses the main reserve. Ember is a smaller fuel stop. Check
free slots and the recorded stock deltas. Existing stationed and flying
combat reserves reduce the one-time allowance. The depots have finite
fuel priced from fleet terms, probes and freight. No ships respawn.

Vigil waits for previously launched hostile flights to that planet to resolve.
Its separate receipt covers two deployments at opening when both sites exist,
then five daily deployments. Each carries 14,000 metal, 8,000 crystal and
18,000 deuterium plus flight fuel. Two Large Cargos and four cruisers stay
at the destination. Existing stock counts. Scouts and the remaining Sunday
tender shifts have a separate allowance within the same receipt. After losses
or exhaustion, further deployments need real resupply. Missed days do not pile up.

The first confirmed relief launch consumes one radio opportunity. A false
announced field means Global was off. Check the Galaxy Mission Log with chat
closed. The public clue uses real depot coordinates and shows a convoy deadline
only while its flight is outbound. Never publish private reports or return times.

Check each order by source. A null result without rejection awaits admission,
launch or settlement. A rejection consumes that opportunity. A fleet result
identifies a launch. Check leg, deadline, settlement report and destination
stock separately before claiming delivery or combat. A single recovery pass
is available with `orbit warfare advance "$U" "$E"`. Check status again.

## Scouting and counterplay

Every three hours the commander tries an ordinary three-probe flight, using
a depot if Vigil cannot launch. A recent report can prompt a small raid.
Every twelve hours the Bell can pay for a salvage sweep. Only disclosed
returning recyclers or Large Cargos provide intercept deadlines. A later
freight gate has its own yard and unload checks and remains independent.

Heavy responses require a probe under ten minutes old showing at least 200
battleship equivalents of mobile combat strength, or a paid sighting of at
least 100 returning freighters or recyclers and a faction raid in the prior
seven days. Visible defenses and escorts can rule a fight out. One heavy
strike can be away, with at most one launch per captain in 24 hours. A heavy
flight takes at least five minutes. The force is fixed at launch. A friend
can send a Hold, the target can leave, and other hunters can raid the base.
Battle service links each participant to the same report and faction losses.

Each successful scan costs 5,000 deuterium. Compare opening-bell fuel_micro
with the prior reading, accounting for deliveries or losses. Warfare status
reports scans_left. Starting twelve hours in, below 38 scans, Ash can send
one paid four-cargo transport with 90,000 deuterium. Verify departure and
delivery separately. Looting the fuel or destroying its carriers can prevent
resupply. Losing the moon cuts off new scan leads and unsubmitted intercepts.

## Emergency stop

For a serious malfunction only, permanently close new scripted orders
for this epoch. Accepted flights still fly and all earned outcomes remain.

```sh
orbit warfare stop "$U" "$E"
orbit warfare status "$U" "$E" | jq -e '.active == false and .schedule.stopped'
```
