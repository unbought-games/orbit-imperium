# S001 recruitment

Apply migration 0086 after the installed salvage migration. Leave the opening beat at
`salvage`. An empty schedule makes no appointments or offers. Use the existing
game worker with allied Hold and the ordinary bot policy enabled. Use the
current epoch and the two approved RFC3339 instants on separate UTC dates.

```sh
E=$(orbit opening status "$U" | jq -er '.epoch')
orbit opening-bell status --universe "$U" --epoch "$E"
orbit opening-salvage status --universe "$U" --epoch "$E"
orbit recruitment status "$U" "$E"
orbit recruitment schedule "$U" "$E" "${FIRST:?}" "${SECOND:?}"
orbit recruitment status "$U" "$E"
```

Schedule during the salvage wave, before the first enlistment. Confirm Vigil
and at least one staffed station exist. Scheduling reserves two distinct
unaffiliated pilots. If a suitable pilot is missing, scheduling immediately
introduces a new unaffiliated bot with its own ships and fuel. The ordinary bot
cap must have room for each missing pilot. Lack of capacity or due work during
provisioning rolls back scheduling. Resolve the condition and repeat with the
same dates. An existing schedule cannot be overwritten or restarted by replay.

The worker checks once per minute. A single manual pass uses
`orbit recruitment advance "$U" "$E"` and the same command receipts. Check
`opened_at`, the invitation count and each pilot's ID, fallback flag, membership
time, announcement time and fleet. Sleep and command budgets still apply. If
the first pilot joins late, the second must wait for a later UTC day. Global
can be off. A null announcement then leaves the accession visible in the log.
Only the public change of colors goes to the newspaper.

Inspect the fuel flight for an outbound leg and then a delivery. The guard
should reach Holding for eight hours. The displayed flight deadline follows
its current leg. Check actual mission reports and stocks after settlement.
A rejection, an unavailable station or loss of ships needs investigation.
Do not replace losses or resubmit a committed command under a new identity.

To stop future scripting for this epoch, run
`orbit recruitment stop "$U" "$E"` and verify `active` is false. This leaves
existing memberships, ordinary voluntary alliance commands, letters, recorded
service, accepted flights and earlier opening activities intact. It does not
recall fleets. Use a fresh disposable development world for a new rehearsal.
