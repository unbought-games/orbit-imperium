# Keel Station

Only install on the season branch after migrations 0086 through 0088. Use the release binary in the configured operator session. All times are RFC3339 with offsets. The ordinary opening must already have reached salvage and have a working worker, Tern, Vigil and salvage installation. No schedule means no planet or story. Use the current universe UUID in U.

```sh
E=$(orbit opening status "$U" | jq -er '.epoch')
orbit keel status "$U" "$E"
orbit keel preview "$U" "$E" "${PREVIEW_AT:?approved preview instant}"
orbit keel status "$U" "$E"
```

At preview the worker waits for due game inputs to settle before choosing a vacant site near 1:48:7. Check the returned coordinates and civilian ID, visit the actual planet through the Galaxy mission log, and check that Transport is closed. The crew accepts friend requests. Check a real nonzero Hold quote from an independent captain. Repeated advance runs the same worker step.

Only after timing actual return flights and checking supply from two or three active human empires including a run without the leader, post the approved fixed whole-unit bill. Each amount must fit the dedicated storage. A different bill or date cannot replace the first one.

```sh
orbit keel bill "$U" "$E" "${METAL:?}" "${CRYSTAL:?}" "${DEUTERIUM:?}"
orbit keel status "$U" "$E"
```

**Hold freight for the draw release.** This binary cannot publish a draw. Require its durable secret, public odds, commitment and verification procedure in the game first. Publication must bind the installed site and exact bill in the same epoch. After verifying the publication and approval for the freight instant, use the combined release.

```sh
orbit keel freight "$U" "$E" "${FREIGHT_AT:?approved freight instant}"
orbit keel status "$U" "$E" | jq '.yard | {planet,visible,freight_open,commitment,odds,next_shift,dock,installed,batch,finishes_at}'
```

Verify with Global disabled. Compare a small delivery report with the stock in the log. A delivery exactly three hours before a UTC shift qualifies. A raid at the shift takes precedence. Only surviving cargo moves from dock to installed. Last docking is January 3, 2027 at 15:00 UTC inclusive, final shift at 18:00 UTC and launch at 20:00 UTC. Before freezing totals, drain ordered contacts through 18:00 and run advance after that instant. Verify no outstanding next shift and reconcile the three installed totals.

```sh
orbit keel stop "$U" "$E"
orbit keel status "$U" "$E"
# Only after clearance
orbit keel resume "$U" "$E"
orbit keel advance "$U" "$E"
```

Stop pauses provisioning, friendship acceptance, new freight and new battery purchases. Ordinary attacks, Holds, flights already launched, paid orders and shifts continue. Never reinstall, replace losses or edit the opening schedule to pause the yard.
