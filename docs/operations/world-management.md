# World management

The production `orbit` binary includes `world` commands. They connect directly to PostgreSQL using `DATABASE_URL`; use `--universe UUID` or `ORBIT_UNIVERSE_ID` when the database contains more than one universe. Database access is the authority; no additional admin account or HTTP endpoint is required.

In a checkout, `./orbit` builds the normal binary when needed and supplies this worktree's local database connection. Explicit `DATABASE_URL` takes precedence and never falls back after a connection failure.

```sh
make dev
./orbit world show --user user
./orbit world set ships 1:50:8 cruiser=100 --user user
./orbit world set research rival astrophysics=15
./orbit world set resources --user user --all-planets metal=1000000
./orbit world add planet --owner user --planet 1:58:8 --name Colony
./orbit world add bot --name neighbor --near 1:58:8 --preset strong
./orbit world attack 1:50:8 --from 1:49:7 --arrives-in 30s
./orbit world queue 1:50:8 building metalmine=13 --arrives-in 2m
./orbit world finish queues 1:50:8
./orbit world clear queues 1:50:8
./orbit world message user --from trader --text 'Fleet approaching'
./orbit world report user --kind espionage
./orbit world scenario apply edits.json
./orbit world scenario save experiment
./orbit world scenario load experiment --replace
make dev-reset
```

Planet names are labels. Select planets only by galaxy:system:position; select players by username. On fleet commands, optional `--user` selects the sender and checks ownership of `--from`, not the destination. Catalog names are case-insensitive. `show` lists coordinates, owners, catalog vocabulary, and queues. Output is JSON for scripts and agents.

Edits bypass gameplay payment and waiting but maintain the game records together. Creating queues grants the paid work; cancellation refunds their recorded value. Missions consume the selected stationed ships and cargo, carry their existing valuation, and run through ordinary arrival/combat/return processing; the operator may override timing. Report examples do not alter inventories or battle outcomes. `set` changes only listed items. `give` adds to existing amounts. Editing an active building or research operation requires finishing or clearing it first.

Commands can run while a matching-version server is serving. A shared transaction gate coordinates mutations; each edit briefly holds it exclusively across all database worlds. Worker calculations are fenced and retried against the new facts. Due gameplay is processed before a patch. Replacement is explicit and rotates the selected world's epoch. Connected clients receive the normal invalidation signals. Apply the world-management release to serving processes before using its online editing commands; older binaries do not participate in the gate.

A command generates an operation ID. Supply `--operation-id UUID` when retrying an action after an uncertain result; the same ID and request return the original result. Reusing the ID for a different request fails. A new event command intentionally creates another event.

See [scenario authoring](../../scenarios/README.md) for JSON batches, save/load semantics, credentials, and exported source facts. Existing worlds keep their active rules; use `orbit rules` explicitly to change retained-world rules. The playground uses the current bundled standard rules when created or reset.

`dev-seed` and the old binary `dev-reset` commands are retired. Historical foundation fixtures are available only through test-support commands, not through development startup.

## Timed empire bans

Upgrade the serving processes, workers, and operator CLI together before applying the first ban. Existing empires start with no ban.

Select the universe and the empire's username. Durations use real-time units such as `30m`, `12h`, or `1d`. A new ban sets the deadline from the time it is applied. Reuse the operation ID when retrying the same request.

```sh
./orbit world ban vega --universe "$UNIVERSE_ID" --duration 1d --category harassment --reason "Repeated harassment in chat."
./orbit world ban vega --universe "$UNIVERSE_ID" --duration 1d --category harassment --reason "Repeated harassment in chat." --operator-notes "Reviewed reports 41 and 43." --force-vacation --planet 1:50:8 metal_mine=20
./orbit world show --universe "$UNIVERSE_ID" --user vega
./orbit world unban vega --universe "$UNIVERSE_ID"
./orbit world ban-history vega --universe "$UNIVERSE_ID"
```

Every new live ban requires a player-facing reason and one category. Use `bashing` for violations of the repeated-attack rule, `harassment` for conduct directed at another player, and `inappropriate_content` for offensive player-created content, including messages, planet or moon names, and images. The empire sees that text in the banner and Game settings while the ban is active. Use the optional `--operator-notes` field for private decision details. The operator CLI's `ban-history` command lists decisions and early lifts for that empire, including the operation ID, time, original deadline, reason and notes. Older receipts have nulls for details that were never recorded. The history remains available after expiry, replacement by a later ban, or early lift.

The `offense_counts` object in `ban-history` gives the number of committed bans in each category for the selected empire and universe. Read it before imposing a new ban to get the previous-offense count. Each distinct ban decision counts once, including after expiry or an early lift. Retries, lifts, and historical decisions without a recorded category add zero. Operators choose the duration of manual bans.

The seventh qualifying attack on one active planet or moon in a rolling 24 hours issues a bashing ban in the same transaction as combat. The engine reads retained combat evidence and counts a group battle once per attacker. The first three bans in the bashing category last one, three, and seven days and start forced vacation immediately. Subsequent bans last seven days and leave the empire’s vacation setting alone. Orders already in flight when the empire received a bashing ban cannot trigger another penalty for that wave. An overlapping longer ban keeps its deadline.

To read the current bashing count in a script, select the category by its stable name.

```sh
./orbit world ban-history vega --universe "$UNIVERSE_ID" | jq '.offense_counts.bashing'
```

Scenario exports include the category, when known, and the public reason for an active ban. An exported legacy ban states that its original reason was unrecorded. Private notes and earlier decisions stay in the database. Use a database backup to preserve moderation history when replacing a world.

The ban prevents the empire from issuing game orders. Fleets, construction, research, and manufacturing already underway continue. The player can sign in, see the universe, read and archive reports, and play their other empires. A ban by itself leaves the empire open to new attacks.

Add `--force-vacation` to start vacation immediately, including when fleets or queues are active. Normal vacation protection and production rules then apply. When the ban expires or is lifted early, the empire stays in vacation until the player leaves. A player may leave forced vacation immediately after regaining control. If the empire already had an ordinary vacation, it keeps its original minimum stay.

To change saved production percentages in the same operation, select `--planet G:S:P` or `--all-planets` and supply the desired settings. Use `metal_mine`, `crystal_mine`, `deuterium_synthesizer`, `solar_plant`, `fusion_reactor`, or `solar_satellite`, in increments of ten from 0 through 100, subject to the universe's enabled producers. Each change settles accrued resources first. The new percentages take effect immediately on an active planet. During vacation they stay saved and take effect when the player leaves. For different percentages on multiple planets, submit one atomic batch using `world scenario apply`.

```json
{
  "version": 1,
  "edits": [
    {"op":"ban","user":"vega","duration":"1d","category":"harassment","reason":"Repeated harassment in chat.","force_vacation":true},
    {"op":"set","user":"vega","planet":"1:50:8","production":{"metal_mine":20}},
    {"op":"set","user":"vega","planet":"1:51:8","production":{"crystal_mine":30}}
  ]
}
```

In the output of `show`, `players[].active_ban_until` is the exclusive end in Unix milliseconds, or `null` when the empire can play. The operator can lift the ban early with `unban`.
