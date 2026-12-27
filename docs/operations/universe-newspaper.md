# Universe newspaper

The press closes on Tuesday, Thursday and Saturday at 12:00 UTC. A saved lineup becomes a numbered edition. An empty lineup records a missed deadline.
Players can send signed or anonymous tips, respond to interview requests, and
place one free advertisement per edition. Published articles have public
clipping links. Printed editions retain their original copy when a later
edition runs a correction.

## Enable a newsroom

Set `ORBIT_NEWSROOM_READ=1` on both roles to keep the archive, evidence
collection and player desk available. Only the worker needs
`ORBIT_NEWSROOM_KEY`. A key by itself cannot start an edition. The former
`ORBIT_PRESS_OPENAI_API_KEY` is reserved for the local rehearsal CLI.
Provider credentials and the private MCP endpoint belong to the server.
Editorial and caption requests default to `gpt-6.3-astra` with high reasoning.
Startup alone never authorizes publication, delivery or art.

Read `orbit newspaper status UUID` for the current epoch. Keep one private
operator JSON file per universe outside the checkout. Use a new UUID for
`generation` on cutover. Use a future Tuesday, Thursday or Saturday noon UTC
in Unix milliseconds for `first_deadline`. Supply all six reviewed Markdown
strings in `controls`. Each desk receives its own voice, writing and
investigation instructions. Keep player identities, credentials, director
notes and old drafts out of these controls.

```json
{
  "epoch": "<current epoch UUID>",
  "generation": "<new UUID>",
  "first_deadline": 1893499200000,
  "intake": true,
  "enabled": false,
  "delivery": false,
  "publication": false,
  "art": false,
  "contact_limit": 2,
  "uncapped_first": false,
  "controls": {
    "charter": "Shared editorial standards",
    "research": "Independent research instructions",
    "editor": "Editor brief",
    "community": "Community brief",
    "salvage": "Salvage brief",
    "diplomacy": "Diplomacy brief"
  }
}
```

Apply with `orbit newspaper configure UUID < settings.json`. Check the returned
epoch, flags, prior deadline and placement collisions. Reuse the generation
and first deadline for subsequent changes. The transition fences legacy
leases and preserves their original records. A generation change supersedes
unprinted work. Resolve any ad collisions before enabling publication.

Set `enabled` for reporting, `delivery` for reviewed personal outreach,
`publication` for printing and `art` for newly printed illustrations and
captions. Disable all four and reapply to stop. Keep intake enabled for
submissions or disable it separately. Recheck status, receipts and actual
notice counts before resuming. An explicit configure clears the provider
pause. Inspect any pending or uncertain charges first. Never restore a
credential to a worker from before this upgrade.

## Local development

`make dev` loads the following settings for the backend from
`~/.config/orbit-imperium/press.env`. Shell environment settings take
precedence. Use a private file outside the checkout.

```dotenv
ORBIT_PRESS_OPENAI_API_KEY=
ORBIT_PRESS_EDITOR_MODEL=gpt-6.3-astra
ORBIT_PRESS_WRITER_MODEL=gpt-6.3-astra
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

Without an activation record the local CLI retains the older daily fixture
clock. With an activation it advances one assignment round at a time in a
local development database with personal delivery and art disabled. Always
use a disposable database. The simulated print creates local notices there.

The live clock starts four hours before press time. Each desk can dispatch
a separate researcher. Pitch and investigation sessions use
the prior desk handoffs and evidence IDs. Save the facts needed to check
a lead in the handoff, since raw discovery searches stay in their original
session. Pitches precede commissions. A fresh editor reads
clean copy before seeing reporting, returns edits to the original writer
and approves the exact revisions in reading order. A change invalidates
approval. The printer may close during the noon UTC minute. A restart after that minute records a miss even if copy was approved. Missed deadlines never produce backlog editions.
If writing ends without any filings, the worker skips the cold read and proof.
The issue shows phase `empty` and closes with reason `empty_lineup`.

Ordinary evidence closes 48 hours before print. The read-only analysis tool
uses a bounded SQLite slice of the private historical index. Signed combat
attachments can release related events after an unambiguous match. Tips,
replies and ads remain open until the deadline. Private replies stay outside
the citation index. A reporter proposes one message. The editor can send at
most two across the entire issue, including replies. Delivery opens 150
minutes before noon and new interview questions close 120 minutes before
noon. A decline, mute or silence stops further questions.

The private `press_rounds` ledger retains inputs, notes, evidence versions,
outputs and usage. Restrict exports to operators. To inspect a decision,
copy its checkpoint and the corresponding released evidence to an isolated
workspace. Replay only against that copy without credentials or delivery tools.
Never edit the live ledger or feed a historical answer into a new assignment.

The editor chooses which stories to illustrate. The lead receives a landscape illustration by default.
While the art desk works, the edition and its clippings are already readable.
The desk uses the article's cited evidence and eligible visual references.
Reports submitted by players contribute only their shared projection. Visible
fleet composition, debris amounts, planet appearance, and insignias help
establish the illustration. The credited writer sees the finished image and
files an in-universe caption in their own voice. The accessible image description
describes the scene. A caption retry reuses the stored image. An uncertain charge blocks automatic resubmission.
The resulting WebP lives in the configured asset store. In split-role
installations, point the API and worker roles to the same persistent asset
store. Image generation uses the newspaper's API key and incurs a separate
image-generation charge. Only newly approved editions are eligible.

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


## Usage and recovery

Each request reserves an allowance under the activation lock and records
the returned usage. For Astra, an exact continuation with the same tools
uses the previous measured input count plus a byte allowance for the new
input and framing. A changed prefix or tool list requires a fresh allowance
for the entire request. Admission assumes no cache hits and reserves the
full output limit. The hold is replaced by estimated usage on settlement.
Costs are estimates in millionths of a US dollar.
An absent price or missing usage retains the reservation. Compare separately
with the provider project bill. Defaults are $40 per issue with $8 reserved
for final review, and $350 per 30-day interval from the first deadline.
`uncapped_first` explicitly exempts only the first deadline from these
admission limits. Its charges still count toward subsequent decisions.
The worker does not change billing settings. Confirm the project has enough
credit and review the active tariff before enabling it.

Check `newspaper status` for the current provider pause, failed assignments,
uncertain requests, delivery count and estimates. A quota or credential
failure pauses new calls until an operator reconciles the provider account.
Use the recorded request IDs. Keep unconfirmed attempts on hold. A provider
pause does not discard approved text. Disable publication separately if the
integrity of an edition is in doubt.
