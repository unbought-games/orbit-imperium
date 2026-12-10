# Vigil

Use the season image's `orbit` binary with the operator database connection.
Migration 0084 adds the faction and order receipts. The existing universe must
have moon and Sensor Phalanx rules enabled and at least one eligible foreign
planet in Galaxy 1. The worker uses the configured [opening schedule](s001-opening.md).

```sh
U=d0cc4915-5e59-4b1b-a223-df1e2048ef18
E=$(orbit opening status "$U" | jq -er '.epoch')
orbit opening-bell status --universe "$U" --epoch "$E"
orbit opening schedule "$U" "$E" vigil "${VIGIL_AT:?set the approved RFC3339 release instant}"
orbit opening-bell status --universe "$U" --epoch "$E"
```

The first due pass picks a free homeworld slot near system 50 and records Vigil,
its moon and the Sons alliance together. If a player already owns the faction
name or tag, the worker chooses an available variant and preserves the player's
alliance. The recruiter's public alliance page preserves the coordinates. The worker advances the transport, paid scan and
radio messages with the game clock. Repeating a step recovers its original
command. To run one worker step manually, replace `status` with `advance`.
Use the same release instant when repeating the schedule.

Check `moon_parent == installation.vigil` and `phalanx == 10`. The first scan
spends 5,000 deuterium from the moon. A successful demonstration reaches
`installation.stage == "complete"` with a non-null fleet and scan report,
a positive observed count and matching `arrival_at` and `docked_at` in Unix
milliseconds. An empty scan or expired prediction sends no tactical line. When Global is
disabled, the worker retains the coordinates and any earned docking reply for
delivery after chat is re-enabled. The status reads
current fuel and building level, so later expenditure or moon destruction is
visible. Replaying setup preserves losses.

An operator can nominate a foreign planet for one additional paid observation.
Keep the same source UUID to recover that purchase. A returning human harvest
fleet visible to the Bell can receive a private warning. A three-cruiser patrol
can launch from Vigil when an ordinary flight can reach the home planet just
after the observed return. It spends its own fuel and respects player protection.

```sh
orbit opening-bell scan-returns --universe "$U" --epoch "$E" \
  --planet "${PLANET:?set the planet UUID}" --source "${SCAN_SOURCE:?set the stable scan UUID}"
```

For a dedicated character's ordinary fleet action, pass a JSON `BellOrder` on
standard input and keep the same source UUID and payload across retries.

```sh
orbit opening-bell order --universe "$U" --epoch "$E" --role recruiter \
  --source "${ORDER_SOURCE:?set the stable order UUID}" < order.json
```

Use `{"type":"Launch","intent":...}` with the game's normal fleet intent, or
`{"type":"Scan","planet":"planet-uuid"}` for a paid report without return orders.
A launch obtains an ordinary quote and binds its accepted terms to this source.
A committed command returns its actual fleet or report ID. A pending command
can be inspected again by repeating the same invocation.
