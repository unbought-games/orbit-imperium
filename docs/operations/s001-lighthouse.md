# Andromeda · The Lighthouse

Apply Keel 0089, Ark 0090, Mobilization 0091, then Lighthouse 0092. All gates start closed. Run the same approved season revision in the API and worker. Use the existing Bell controller and the existing salvage beat. Publish the Ark terms and schedule industrial supplies separately before starting the watch. No ship or research is granted to the volunteer.

## Read-only rehearsal

In the approved operator environment record the epoch from `orbit opening status "$U"`. Inspect `orbit opening-bell status --universe "$U" --epoch "$E"`, `orbit mobilization status "$U" "$E" 10000` and `orbit lighthouse status "$U" "$E"`. Use the following query in a private read-only session on a current rehearsal snapshot with psql variables U and E. Keep the results private. Check the installed rules against the simulation profile, including drive, combat, equipment and speed settings.

```sql
BEGIN READ ONLY;
WITH stationed AS (
 SELECT b.owner,b.id, jsonb_object_agg(i.item->>'id',i.count)
 FILTER(WHERE i.count>0) stock
 FROM bodies b LEFT JOIN inventories i ON (i.owner,i.body)=(b.owner,b.id)
 WHERE b.universe=:'U' GROUP BY b.owner,b.id
)
SELECT b.owner,b.galaxy,b.system,b.position,b.max_temperature,s.stock,
 (SELECT jsonb_object_agg(research,level) FROM research_levels WHERE owner=b.owner) tech,
 (SELECT jsonb_object_agg(building,level) FROM building_levels WHERE body=b.id) buildings,
 (SELECT jsonb_agg(jsonb_build_array(data->'leg',data->'ships',data->'due_at'))
  FROM mission_fleets WHERE universe=b.universe AND owner=b.owner
  AND data->>'leg' IN ('Outbound','Returning','Holding')) active
FROM stationed s JOIN bodies b ON b.id=s.id
WHERE b.owner IN (SELECT player FROM s001_lighthouse_worlds WHERE universe=:'U' AND epoch=:'E'
 UNION SELECT recruiter FROM s001_opening_bell WHERE universe=:'U' AND epoch=:'E')
ORDER BY b.owner,b.id;
ROLLBACK;
```

Each active fleet appears once per world of its owner. Count it once, only if it can return and deploy in time. Include the largest plausible concentration at one planet, its actual defenses and satellites, plus separate potential allied owners. Exclude missiles and remote static defenses. Remove identifiers before preparing offline inputs.

From the checkout run the reference matrix and the build clock.

```sh
cargo run -p orbit-engine --example lighthouse < docs/operations/s001-lighthouse.jsonl
cargo run -p orbit-engine --example lighthouse -- timeline
```

For a fresh estimate, replace the synthetic numbers in a private copy. Each line is an array of forces, attacker first, host second, then one entry per Hold. Tech is weapons, shielding, armour. The example calls the game resolver with five deterministic seeds, prints outcomes, rounds and survivors, and never connects to a database. The fixtures cover standing alone, one and two strong Holds, two smaller Holds and escaping with the mobile fleet. The same strike must generally beat the strongest solo stand while leaving an expensive coalition victory possible. If current technology or the rules change that result, hold activation for a new rehearsal.

At deployment the recruiter’s existing combat levels select a fixed wave of 5,200 battleships and 2,600 cruisers, or 9,500 and 4,750 with all three levels zero. No technologies are modified. Each of two new planets gets one wave at creation. Red Anchorage also gets 1,600 probes and eight million deuterium. Last Light gets two million deuterium and one attempted Deploy to Red Anchorage after 24 hours. Launching spends normal stock and fuel. A missing ship can ground the wave. There is no replacement. The log identifies both positions and shows the public departure plan followed by the accepted arrival. Rehearse the slow approach at several candidate worlds and check two allies can quote a nonzero Hold in time. Check the commander's free fleet slots and fuel while other chapters run.

The timeline uses a speed-five universe, Shipyard 12, 40° maximum temperature, full satellite power, no other generation and Hyperspace Drive 7. It prices two complete arrays of 10,000 satellites, one second of research, a Dreadnought and flight from system 1 to 100. With Nanite 1 this takes 553,527 seconds, leaving 51,273 seconds for supply and player delays between Dec 20 and Dec 27 at midnight UTC. Nanite 0 takes 1,093,219 seconds and misses that window. Confirm the actual materials, yard queue, Lab 12, Hyperspace Technology 6, drive, flight fuel, coverage and start time on the rehearsal before choosing the hour. Actual retained rules and the player's own quote govern. Existing Graviton ends the watch. A completed human yard order is eligible for first-hull recognition even before activation.

## Operation

After approval, schedule once with exact RFC3339 instants. START must fall on Dec 20 UTC and END is exclusive, no later than Dec 31 at midnight UTC.

```sh
orbit lighthouse schedule "$U" "$E" "$START" "$END"
orbit lighthouse status "$U" "$E"
```

The worker creates the two new worlds once under the world edit gate. Inspect base, reserve, wave, deploy_at, reinforcement, refused and flights. Use `orbit lighthouse advance "$U" "$E"` for an ordinary recovery pass. An already accepted flight keeps its manifest. A missed probe interval does not backfill. A public volunteer or a paid threshold-bound batch opens the watch. A stand-down ends it when the planet is no longer public and the paid queue cannot reach the target. A faster builder can beat the strike. At impact a designated defender victory records one Ark event against the published project. Inspect reports as their entitled recipients. Rebuild orders still need the normal player confirmation, a supply release, and paid manufacturing.

Emergency stop is terminal for the epoch. Run `orbit lighthouse stop "$U" "$E"` and verify active is false. Stopping closes new admissions. It cannot undo a launch, restore losses, cancel a paid queue or stop another chapter.
