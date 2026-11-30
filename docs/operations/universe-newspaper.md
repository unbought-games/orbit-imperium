# Universe newspaper

The press publishes one numbered edition per universe and epoch at 12:00 UTC.
Players can send signed or anonymous tips, respond to interview requests, and
place one free advertisement per edition. Published articles have public
clipping links. Printed editions retain their original copy when a later
edition runs a correction.

## Enable a newsroom

Set `ORBIT_PRESS_OPENAI_API_KEY` in the server environment. In a split-role
installation, supply it to both API and worker processes, then restart them.
The API advertises the Newspaper destination and enables its routes. The worker
operates the desks and publishes the paper. An empty or missing key leaves the
press disabled. The browser receives only the capability. Provider credentials
and the private MCP endpoint belong to the server.

The editor defaults to `gpt-6.1-terra`, and the writers default to `gpt-6-luna`.
Override these with `ORBIT_PRESS_EDITOR_MODEL` and `ORBIT_PRESS_WRITER_MODEL`.
Use an API project with access to both models and funded generation quota.
Enabling the worker sends newsroom material to the configured model provider.
Anonymous source identities are retained separately by Orbit and excluded from
the tools provided to staff.

## Local development

`make dev` loads the following settings for the backend from
`~/.config/orbit-imperium/press.env`. Shell environment settings take
precedence. Use a private file outside the checkout.

```dotenv
ORBIT_PRESS_OPENAI_API_KEY=
ORBIT_PRESS_EDITOR_MODEL=gpt-6.1-terra
ORBIT_PRESS_WRITER_MODEL=gpt-6-luna
```

To exercise a deadline without waiting a day, run the newsroom on a
development universe. Use its UUID from `./orbit universe list` and choose
a timestamp at or after the closing time for the edition you want to see.

```sh
./orbit newspaper run --universe "$UNIVERSE_ID" --at 2026-11-30T12:00:00Z
```

This uses the real provider and may incur API charges. Reusing the same
deadline resumes pending work. For an interview spanning editions, submit
the reply through the game, then advance to the following deadline.

## Staff memory and evidence

A turn starts with the writer's beat, assignment and relevant newsroom
history. The worker persists model outputs, tool calls and results so a
restart can resume an unfinished turn. The next assignment starts with fresh
context. Story files and notebooks preserve leads across editions, and
reporters can search other desks' work. Keeping the conversation across
turns until the next daily edition is a possible future experiment.

Universe lookup reads public game information. Observations preserve what
the press could establish at a particular time. Tips, interviews and staff
notes carry their own provenance. A reporter can draw the wrong conclusion
from these sources. The editor can commission a correction and replace the
reporter, preserving the original byline.

Campaign authors can call `PgStore::record_public_campaign_reveal` in the
transaction that releases a development to the whole universe. Supply the
player-facing title, text and release time. The press also observes published
campaign closures. Players can choose to tip a reporter about something
they learned privately. Keep future plot outlines outside newsroom inputs.

## Publication continuity

After a provider failure the worker records a cooldown. At the deadline it
can still publish available copy, classifieds and the public census. If no
writer has filed, the Census Desk supplies a short almanac. The archive,
player submissions and interviews continue to work while the provider is
unavailable.
