# Andromeda crossing

Install the season image with Keel 0089, newsroom 0090–0092 and Ark 0093. No migration opens freight. Check applied checksums before upgrading. Run the following only under the usual operator change lock. Keep the ordinary game worker running.

## Publish

Use the existing opening epoch and the planet selected by [Keel Station](s001-keel.md). Verify its coordinates and civilian owner in Galaxy, with the opening at salvage and no freight start. Approve the fixed hull bill using actual round trips, supply and losses with two or three captains and again without the largest. Four optional shield banks each cost 5% of hull crystal rounded up. Four fuel reserves each cost 5% of hull deuterium rounded up. The ceiling per resource including extras is 200 million. Hull and stretch work share one Transport order. Batteries have separate stock.

```sh
E=$(orbit opening status "${U:?season universe}" | jq -er .epoch)
orbit keel status "$U" "$E"
orbit keel bill "$U" "$E" "${METAL:?approved}" "${CRYSTAL:?approved}" "${DEUTERIUM:?approved}"
orbit ark publish "$U" "$E"
orbit ark verify "$U" "$E"
orbit keel status "$U" "$E" | jq '.yard | {planet,bill,odds,commitment,visible,freight_open}'
```

Stop here. Save the public prefix, commitment and terms in the release record. Verify them independently against Galaxy → Mission Log → Crossing chances → Save launch record. Compare the exact prefix, odds, bill, planet and commitment in the public JSON. Check the current chance and finished projection in hundredths of a percent against the display. Keep the launch record for comparison with the final record using the settlement instructions below. Require freight closed. Confirm the database backup covers the private draw table, with restricted operator access. Never export that row, turn on SQL data logging or hand a database snapshot to players. Generation stays inside PostgreSQL and only the public proof leaves it before resolution.

## Open separately

Only after approval use a future RFC3339 instant with offset, after publication. An identical retry is safe. Do not replace the first schedule.

```sh
orbit ark verify "$U" "$E"
orbit keel freight "$U" "$E" "${FREIGHT_AT:?approved instant}"
orbit keel status "$U" "$E" | jq '.yard | {planet,freight_at,freight_open,commitment,installed,dock,next_shift}'
```

Verify the gate at the scheduled time, then check a small Transport review and a nonzero Hold quote. The last eligible docking is January 3, 2027 at 15:00 UTC inclusive. The last shift is 18:00 UTC. Review both the public shift totals and the private unloading receipt with Global disabled.

If a command disconnects, verify first. If the original publish rolled back entirely, repeat publish before scheduling. For a missing or changed commitment, stop with `orbit keel stop "$U" "$E"`. New freight fails closed on verification failure. Preserve pending flights, battles and shifts. Recover the original committed data from protected backup under incident control and compare verify output byte for byte with the recorded prefix and commitment. Never mint a replacement. Resume with `orbit keel resume "$U" "$E"` only after clearance.

## Settlement contract

The ordered MoonDestroyed transaction credits the original Bell once. Publication also reconciles a prior victory under the same installation lock. Both require the registered moon, parent, owner, current epoch, destruction record, matching report and successful destruction audit before launch. Losing the fleet does not revoke credit. A missing body, replacement, failed attempt or pending flight earns nothing. The source is the ordered input UUID (destroyed_moons.data.input and mission_reports.event). Keep the matching combat report and participants private. Later siege integration must reuse that UUID and original impact time. Check that verify shows one bell event, the original time and ten extra projected points. The unfinished chance stays at 5%.

Later siege code owns other designated encounters and their participation evidence. Insert one s001_ark_events row in the same ordered transaction with universe, epoch, kind, source receipt UUID and at_ms strictly before launch. A designated staging or yard victory uses defended, moon destruction uses bell. Each bonus applies once. Damage and repair producers must target a working or offline relay respectively, serialize transitions and avoid duplicate receipts. Use damage or repair with the actual combat or repair source and ON CONFLICT DO NOTHING. Only these effects count. Ordinary dock loot is separate. Chart credit requires a returned survey. Read s001_ark_forecast and never debit body stock again.

Under separate launch authorization, let ordered inputs through 20:00 UTC settle, including all siege outcomes. Run after the final shift and at or after 20:00 UTC.

```sh
orbit keel advance "$U" "$E"
orbit keel status "$U" "$E" | jq '.yard | {next_shift,installed,dock,paused}'
orbit ark verify "$U" "$E"
orbit ark resolve "$U" "$E"
```

Require no next shift and no pending ordered work through launch. A paused, unverified or unsettled yard cannot produce a new result. Drain, inspect and repeat on interruption. Repeated resolution returns the same frozen outcome. The public reveal is available only after settlement. Recompute with Python using the exact posted prefix and commitment, with the resolve JSON saved as result.json.

```python
import hashlib, json
r = json.load(open("result.json"))
digest = lambda text: hashlib.sha256(text.encode("utf8")).hexdigest()
assert digest(r["prefix"] + r["reveal"]) == r["commitment"]
roll = int(digest("roll|" + r["reveal"])[:8], 16) * 10000 // 2**32
assert roll == r["roll"] and (roll < r["chance"]) == r["crossed"]
```

No automatic activation, epilogue or closure is included here.
