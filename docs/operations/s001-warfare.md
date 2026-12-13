# Andromeda · Sons fleet orders

This controller shares the Bell worker. Migration 0087 installs no orders or
schedule. Apply earlier season migrations first. Verify the opening epoch, the
salvage installation, the two dedicated actors, Vigil and the Bell. Leave the
opening beat on salvage. The existing character credentials and Sunday orders
are independent.

Use the deployed operator CLI with the approved start and end in RFC3339.
The start must be at or after salvage. Repeating the same schedule is safe.
Changing it or restarting a stopped campaign is refused.

```sh
E=$(orbit opening status "${U:?universe UUID}" | jq -er .epoch)
orbit opening-bell status --universe "$U" --epoch "$E"
orbit opening-salvage status --universe "$U" --epoch "$E"
orbit warfare status "$U" "$E"
orbit warfare schedule "$U" "$E" "${START:?approved instant}" "${END:?approved cutoff}"
orbit warfare status "$U" "$E"
```

At activation the worker selects up to two free planets near first-hunt stations
in Galaxy 1 and adds fourteen Large Cargo hulls once at Vigil. It supplies
neither fuel nor replacement combat ships. An occupied system can shift a depot
to the next free system. Each initial deployment and each subsequent daily
deployment sends two freighters and four cruisers with 14,000 metal, 8,000
crystal and 18,000 deuterium from Vigil. Once deployed they remain there until
used or destroyed. The daily destination alternates. Rejected orders consume
their opportunity. A missed day does not create a backlog.

The commander probes a rotating salvage empire every three hours. A fresh
espionage report showing ships or stock can prompt an ordinary attack. Every
twelve hours the Bell can pay for a salvage scan. When the freight gate is
installed and open, the commander instead scans the yard every three hours and
sends a probe every six. A positive unload matching an observed arrival can
prompt a second paid scan at the home planet. Only observed returns qualify.
The commander prices a strike against existing inventory and seeks arrival one
to four seconds after the observed return. A late or refused launch is lost.
All scans spend the moon's own fuel. Check the remaining reserve and actual
flight quotes in rehearsal before choosing the schedule.

The status response lists each stable source, task and resulting fleet or
private scan report ID. Treat it as operator data. A null result without a
rejection may be waiting for launch or settlement. The worker handles
recovery. To request one normal pass use `orbit warfare advance "$U" "$E"`.
Check for an incoming deployment in the Galaxy mission log, verify a raid
against the recipient's own movements and combat report and check that a
different player sees no private route.

```sh
orbit warfare stop "$U" "$E"
orbit warfare status "$U" "$E" | jq -e '.active == false and .schedule.stopped'
```

Stopping blocks new admissions for this controller. Already accepted flights,
reports, earned service, installed colonies, earlier chapters and player orders
remain. The Bell's destruction blocks new scan leads and unsubmitted ambushes.
Regular probes can still fly.
