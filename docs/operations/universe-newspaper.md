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
ORBIT_PRESS_IMAGE_MODEL=gpt-image-2.6-flare
```

To exercise a deadline without waiting a day, run the newsroom on a
development universe. Use its UUID from `./orbit universe list` and choose
a timestamp at or after the closing time for the edition you want to see.

```sh
./orbit newspaper run --universe "$UNIVERSE_ID" --at 2026-11-30T12:00:00Z
```

This uses the real provider and may incur API charges. Reusing the same
deadline resumes pending work. For an interview spanning editions, submit
the reply through the unified Inbox, then advance to the following deadline.
The masthead dates an edition by its UTC press deadline. Running the worker
normally uses the current date. An issue produced with the development clock
retains its rehearsal label in the archive.

## Staff memory and evidence

A turn starts with the writer's beat, assignment and relevant newsroom
history. The worker persists model outputs, tool calls and results so a
restart can resume an unfinished turn. The next assignment starts with fresh
context. Story files and notebooks preserve leads across editions, and
reporters can search other desks' work. Keeping the conversation across
turns until the next daily edition is a possible future experiment.

Each staff member starts with a primer on the game and the previous issue’s headlines and figures. The private `read_field_guide` tool explains game mechanics and lets staff inspect public catalog entries under the universe’s rules. A reporter can use it to explain why a ship matters; the actual launch, pilot or result still needs reporting.

Vell reads the filed proofs and uses `edit_copy` to replace a headline, deck or body before choosing the running order. The newsroom retains the original filing, byline and sources. Each change uses the draft’s current revision, passes the filing checks again, and appears in the editor’s tool receipts.

Universe lookup reads public game information. Observations preserve what
the press could establish at a particular time. Tips, interviews and staff
notes carry their own provenance. A reporter can draw the wrong conclusion
from these sources. The editor can commission a correction and replace the
reporter, preserving the original byline.

Each published edition commissions a landscape illustration for its lead.
While the art desk works, the edition and its clippings are already readable.
The desk uses the article's cited evidence and eligible visual references.
Reports submitted by players contribute only their shared projection. Visible
fleet composition, debris amounts, planet appearance, and insignias help
establish the illustration. The credited writer sees the finished image and
files an in-universe caption in their own voice. The accessible image description
describes the scene. A caption retry reuses the stored image.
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

At the editorial meeting and again before the first proof, the worker takes up to four unreviewed letters, oldest first. Each letter stays pending until Vell records a disposition and a reason. Backlog carries into later editions. Vell can file an opinion, refer a factual challenge for verification, reinforce existing guidance, or create a standing instruction for the paper or the article’s reporter desk. Each scope has one active, cumulative instruction. Replacing or retiring one keeps its history and source letter. These records are scoped to the universe and epoch. Removing old agent turns and transcripts leaves the letters, dispositions, guidance versions, and proof assessments intact.

Fresh reporters automatically receive the applicable instructions. Filed drafts carry those instructions into the copy desk. For every selected reporter draft with active guidance, Vell must submit the revision, the current lesson IDs and a written assessment. A missing check, stale revision or mismatched set of lessons prevents selection. A change to the text requires another check. This enforces a recorded review; the quality of the editor’s judgment still needs human evaluation.

## Publication continuity

After a provider failure the worker records a cooldown. At the deadline it
can still publish available copy, classifieds and the public census. If no
writer has filed, the Census Desk supplies a short almanac. The archive,
player submissions and interviews continue to work while the provider is
unavailable.
