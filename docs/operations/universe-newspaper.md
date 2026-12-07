# Universe newspaper

The press closes each universe’s running edition at 12:00 UTC. A saved lineup becomes a numbered edition. An empty lineup records a missed deadline.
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
ORBIT_PRESS_IMAGE_MODEL=gpt-image-2.6-flare
```

Use a development universe from `./orbit universe list`. Start the newsroom
before closing time and advance its clock as evidence arrives. Each invocation
gives each due session one round. Yielded sessions and newly commissioned work
can run on the next invocation, at the same or a later timestamp. Append `--step` to run at most one
model round and return control to the replay clock. For example:

```sh
./orbit newspaper run --universe "$UNIVERSE_ID" --at 2026-11-30T09:00:00Z
./orbit newspaper run --universe "$UNIVERSE_ID" --at 2026-11-30T11:30:00Z
./orbit newspaper run --universe "$UNIVERSE_ID" --at 2026-11-30T12:00:00Z
```

Rehearsals use the configured provider and can incur API charges. You can submit
a tip or interview reply between invocations. At deadline the printer closes
the saved lineup, including when other desks have outstanding work. The masthead
dates the edition by its UTC deadline and the archive labels rehearsals.

## Staff memory and evidence

Staff can follow leads, interview players, file several stories in one session,
schedule their own return, and finish a session with an ordinary response.
Interview replies appear in the newsroom inbox and wake the desks automatically. The wire and incoming tips can also wake every desk. Each desk’s saved tool calls
and results allow an interrupted session to resume. New searches use the time
of the search. Story files, notes, filed copy, the archive and the game’s field
guide are available to later sessions.

The editor sees filings as they arrive and maintains the running edition.
Vell can file original reporting, select a masthead and running order, edit a
story and its sourcing, commission work, and hire or replace staff. The paper
keeps the original filing and byline when a draft is edited. Staff work records
let Vell see how each writer handled previous commissions.

Universe lookup reads public game information. Observations preserve what
the press could establish at a particular time. Tips, interviews and staff
notes carry their own provenance. A reporter can draw the wrong conclusion
from these sources. The editor can commission a correction and replace the
reporter, preserving the original byline.

The editor chooses which stories to illustrate. The lead receives a landscape illustration by default.
While the art desk works, the edition and its clippings are already readable.
The desk uses the article's cited evidence and eligible visual references.
Reports submitted by players contribute only their shared projection. Visible
fleet composition, debris amounts, planet appearance, and insignias help
establish the illustration. The credited writer sees the finished image and
files an in-universe caption in their own voice. The accessible image description
describes the scene. A caption retry reuses the stored image. The editor can revise a caption and resume a failed art assignment.
The resulting WebP lives in the configured asset store. In split-role
installations, point the API and worker roles to the same persistent asset
store. Image generation uses the newspaper's API key and incurs a separate
image-generation charge. An upgrade of an existing universe illustrates its
current front page, and each subsequent edition gets its own assignment.

Campaign authors can call `PgStore::record_public_campaign_reveal` in the
transaction that releases a development to the whole universe. Supply the
player-facing title, text and release time. The press also observes published
campaign closures. Players can choose to tip a reporter about something
they learned privately. Keep future plot outlines outside newsroom inputs.

## Reader feedback

A member can give a clipping one thumbs-up or thumbs-down, change it, or clear it. The editor sees counts per article, including articles with votes but no letters. The public clipping links back to the game for participation.

Letters keep their clipping, optional quoted passage, text, attribution and permission to print in PostgreSQL. Reader identity is stored separately from the newsroom’s copy. A letter can become a source for a published clipping only with permission to print. A cited letter triggers a private clipping notice to its sender. A correction request enters the editorial inbox against its existing dispute.

Vell can browse letters, record a disposition, commission a correction or
adopt a standing editorial instruction. Reader mail and its guidance stay
available across editions. Vell decides which drafts to print.

## Publication continuity

A provider failure records a failure on the affected session. Other desks
remain eligible to run and the printer closes the last saved lineup on time.
The worker preserves the conversation prefix for prompt caching, appending the latest clock, lineup and any failure to each new round. The `press_model_response` event includes the turn, desk, model, input and output tokens, plus cached input reads (`cached_tokens`) and writes (`cache_write_tokens`) when the provider reports them. Both are included in input tokens.
Provider diagnostics include the turn and desk, and the provider request ID
and reason when supplied. Operators can distinguish `published` and `missed`
in `press_production`. The archive contains editions that actually went to print.
