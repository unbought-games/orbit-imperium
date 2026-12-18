# PR and main test performance audit
## November 17, 2026 — Graviton research fixture

Removed the new `satellite_power_starts_graviton_and_completion_survives_restart`
PostgreSQL test before publication. Its direct inventory and building inserts
omitted asset valuation records, so the quote load rejected the fixture with
`CorruptData`. The repair used the world scenario editor, which accepts mobile
ship IDs for ship grants and rejected `SolarSatellite` before the first quote.
Neither failure reached a player command.

The Graviton progression tests cover threshold boundaries, satellite inventory,
fuel, local laboratories, stale commands, and exactly-once completion after
power loss. The existing PostgreSQL standard-upgrade test now asserts the new
research row and initial level. A live browser submission on a disposable
standard world exercised the player command, worker completion and reload.

## November 12, 2026: simulator zero-default interaction update (PR402)

At head `0ee77705`, run `43347386938` attempt 1 left browser job
`131630140206` (features 1/6) running after every other selected job completed.
The two widths of `allied simulation preserves separate technologies` still
clicked the removed “Assume all unknown values are zero” button, then expected
blank allied technology. This stale interaction cannot complete against the
new requested behavior; it is a test expectation defect, not a product regression.
The first run's available logs also omit completion of these two scenarios.
The current run was deliberately cancelled after identifying this action; no
unchanged retry was used.

History and this ledger were inspected: #378 added response-aware navigation,
and #385 migrated other alliance scenarios; neither records a previous repair
for this obsolete simulator action. This is its one explained test repair:
assert zero defaults, then retain the existing nonzero allied technology edits,
submitted primary/allied technology assertions, results, layout, and result
invalidation checks. Use the canonical body path and gate submission on its
response. The existing pure `simulation-allies.test.ts` tests also retain
separate technologies, zero defaults for both sides, and combined unit limits.

The repository-wide audit found this obsolete action only in alliance-attacks;
combat-simulation already checks the button's absence and automatic zero filling.
PR402 owns the repair and latest-revision CI follow-through. No assertions were
removed, scenarios renamed, timeouts added, or new follow-up work deferred.

After cancellation, the retained job log confirms 124 of 126 tests completed;
the two missing completions are the allied simulator cases. The repaired
desktop/mobile cases passed locally (7.03s bundle preparation, 3.8s runner time,
one worker), with the fixture server and temporary bundle cleaned by the runner.
The game implementation and its inspected visual captures are unchanged.

## November 12, 2026: announcement geometry readiness (PR402)

CI run `43349817156` attempt 1 at `d85d1156`, job `131637964572`
(features 5/6), failed the desktop width of
`curated announcement opens from the orb once per account`. The instantaneous
bounding-box assertion read bottom 1250 in a 900px viewport. Failure artifact
`14003148402` shows the long content at the earlier short bubble's lower
position. Main's #401 added the long lazy content and height middleware. The test
awaited content/image visibility, but neither waits for Floating UI's subsequent
ResizeObserver positioning. A local diagnostic confirmed the settled desktop
box is y=12, height=722; the unchanged pass alone does not repair the race.

This is a test-readiness defect. History and this ledger contain no prior repair
for this geometry scenario; #401 introduced these assertions. Merge current main
to reproduce the CI integration, then use the scenario's one repair: assert full
viewport containment before taking screenshots or reading geometry. Keep all four
edge assertions, scroll containment, final-paragraph visibility, dismissal, focus,
and account persistence checks. The same readiness gate covers both widths;
there is no timeout increase, sleep, test retry, or assertion deletion. A lasting
clipping defect still fails the full-containment assertion.

The audit covers both viewport instances and the file's other announcement cases:
this is its only floating bounding-box read; other cases await their own semantic
visibility/focus states. PR402 owns validation and CI follow-through. No product
code changed for this repair.

Validation on integrated revision `633086bb` plus the readiness repair: all
19 simulator/alliance/announcement browser cases passed (6.54s preparation,
40.9s runner time). Both announcement viewport cases also passed with screenshot
capture explicitly disabled (5.32s preparation, 5.5s runner time), confirming
that diagnostic capture does not establish placement readiness. Temporary
diagnostic logging was removed. Fixture servers and bundles were cleaned up.
The tutorial advisor's other bubble geometry check uses synchronous fixed text,
not the lazy editorial size change exposed here; its assertions remain intact.

## November 12, 2026: atomic identity baseline measurements (PR402)

CI run `43354152036` attempt 1, head `8515315e`, job `131652189752`
(features 5/6), failed `player attachments align together and long identities
stay within narrow rows`: name and Bot baselines differed by 10px after resizing
to mobile. Artifact `14004754838` shows them aligned in the failure capture.
The test sampled the two viewport-relative coordinates in separate browser
evaluations and did not wait for fonts. A resize/font/scroll update between
evaluations invalidates the comparison even when both labels share a baseline.
This is a test measurement defect, not evidence of a production alignment change.

The scenario originated in #296; #353 changed center comparisons to baselines,
and subsequent changes updated profile response gates and identity rendering.
The repository ledger/history contains no earlier repair of this measurement
race. Its one repair waits for document fonts and measures all related probes
synchronously in one browser turn. The helper audit found two other sequential
comparisons (ranking attachments and the component dossier); both use the same
atomic helper now. The component scene already waits for fonts. All baseline
tolerances, rank/identity overflow, keyboard/focus, and responsive assertions
remain; no scenario was removed or renamed and no timeout/retry was added.
PR402 owns the shared helper audit and verification; no independent work remains.

The repaired ranking case passed across its three viewport transitions (5.20s
preparation, 2.6s runner time). All three identity component cases passed (3.85s
preparation, 3.1s runner time), and component TypeScript checks passed. Runners
cleaned their temporary bundles and servers; the game UI code is unchanged.

## November 10, 2026: PR #384 queue startup failures

Queue run `42837687421` tested integration `946cd964c7256c1d0b9b079ee6e037dc4baac28d`
for PR head `b7c4c918`. Native/database checks passed, but two browser cases
failed and GitHub removed the PR from the queue once. This is not a successful
merge or an infrastructure-outage diagnosis.

- `client-update.spec.ts`: `a click during quiet session recovery is explicitly
  refused (1440x1000)` failed its initial Empire-heading assertion before reaching
  session recovery. Job `129904355451`, artifact `13775915646`. The failure
  snapshot already contains the heading. This scenario originated in PR #348;
  unlike the separate session-rotation scenario retired in PR #355, no prior
  repair was found for this case. Bootstrap delivery is already response-gated;
  the evidence does not establish the precise cause of the late render. Removed
  this desktop variant under the unexplained-failure rule rather than applying
  a speculative wait or rerunning unchanged.
- `vacation.spec.ts`: `vacation review, commitment, minimum and return at 1280px`
  failed to find Leave vacation mode after its final reload. Job `129904355556`,
  artifact `13774304482`. The snapshot contains the enabled button. The journey
  previously received the screenshot-helper repair documented in
  `docs/verification/vacation.md` and the later response-gating sweep. Removed
  the failed desktop variant outright; did not repair it again.

The mobile variants remain, and vacation blocker/rejection coverage remains at
both widths. The shared bootstrap-response helper is already used at both
failure sites; inspection established no new helper defect to patch or delegate.
Do not infer a diagnosed race or successful repair from these deletions.
Retained deterministic protection includes coordinator tests for explicit refusal
without sending, queueing or persistence, and engine vacation tests for exact
minimum duration, production preservation, blockers and exit behavior.

Validation: four retained browser cases passed (1.981s module preparation, 6.4s
runner; cases 2.0–5.6s), 71 coordinator tests passed (0.684s runner), and eight
engine vacation tests passed (0.39s preparation, 0.26s execution). No browser
timeouts, assertions, production behavior or CI protections changed. Task-owned
fixture servers and browsers exited; no database or Docker resources were started.

## November 10, 2026: obsolete normal-motion shell assertions

PR #384 run `42831197283` at head `519dec7c` failed the 390px and 1280px
`navigation limits motion to desktop hover colors ... with no-preference` cases
in browser job `129882198228`. Each recorded nine animation-start events and
expected none. The integration includes main's intentional Briefing animation
from PR #382; the test observes the entire document, not just navigation.
The two reduced-motion variants passed, as did the native checks and databases.

History confirms the same scenario already consumed its repair in PR #369
(`17778e49704c9b54ccb00ab66a5648a1c78f82bd`), documented in
`docs/verification/sidebar-hover-transitions.md`: its blanket no-motion assertion
was expanded to allow requested sidebar color transitions. Removed the two
failing normal-motion cases outright under the one-repair policy. Kept the two
reduced-motion cases and all their assertions unchanged. No new exemptions,
timeouts or unchanged retries were added. No production animation was changed.

Retained cheap coverage in `navigation-motion.test.ts` checks the desktop and
no-reduced-motion media guard, eligible sidebar controls, color-only 150ms
transitions, and the required override of the global reset. Its first run hit
Vitest's CSS-module stub through a raw import; after checking this ledger and
its absent prior history, its one repair reads the stylesheet with Node instead.
It passed in 0.145s. The two retained browser cases passed (1.992s preparation,
3.4s runner total, 2.4s each). Briefing's dedicated browser cases already cover
its intended animation and reduced-motion behavior. Audit found no other
`uiMotionEvents` observer outside this scenario. There is no independent
follow-up or shared helper defect left open.

## November 10, 2026: espionage missile disclosure fixtures

New deterministic tests caught two fixture-authoring mistakes on their first
runs: the world editor requires `op: "set"` before deserialization, and simulator
input counts are numbers rather than the report's decimal strings. Checked this
ledger and file history; neither new case had a prior repair. Added the missing
operation and corrected the expected simulator input type. Both passed their
single repair runs, retaining exact missile visibility and combat exclusion
assertions.

Removed both new `missile intelligence survives report navigation and sharing
at {1440,390}px` browser cases after their second failure. First attempt: an
inbox fixture incorrectly supplied the full report as its preview, and its
locator expected the exact accessible link name `Espionage`. The single repair
projected the preview's allowed fields. Second attempt: the report rendered
correctly, but the locator still missed the actual name `Espionage · Nova Roma`.
Both runs failed at the first inbox assertion; neither established successful
browser validation. No timeout increases or third repair were made. Existing
browser tests remain unchanged.

Retained coverage is deterministic: real engine arrival tests across twelve
probe/technology combinations, the shared engine-produced defenses fixture,
client report/preview schema checks, static report rendering and hidden-section
checks, separate preview totals, shared-report projection, and simulator
exclusion. A separate disposable capture-only browser session inspected inbox,
detail, unknown, and public report screens at both viewport sizes; it is not a
replacement regression test or a claim that the removed cases passed. Failure
evidence and measured phase timings are recorded in
`docs/verification/espionage-missiles.md`. There is no outstanding shared fixture
defect or independent follow-up work from these local authoring mistakes.

## November 9, 2026: fixture navigation readiness sweep

The report-glance and missile-report failures shared one test-design defect:
a bare `page.goto` or `page.reload` followed by assertions on lazily fetched
data, so the assertion deadline started at HTML load. Audited every bare
navigation in the routine fixture browser suite (`uiFiles`): 341 sites in 53
specs now wait for the response their next assertion depends on. Each site
uses a named helper in `fixtures/responses.ts` or the existing
`withGalaxyResponse`:

- In-game screens gate on `GET /api/v1/bootstrap`, which carries the initial
  game snapshot on a direct load. `/overview` is not requested on that path.
- Report lists gate on the list POST with `filter.unread_only === false`, not
  the shell's unread-badge query. Report details gate on `POST /reports/{id}`
  and shared reports on `GET /api/v4/shared-reports/{token}`.
- Galaxy, High Scores, Messages, Alliance and insignia screens gate on their
  own Galaxy, rankings, social, alliance and insignia requests.

Left bare on purpose: intentional loading, error and held-response scenarios;
static playgrounds without API data; public, auth and bootstrap-failure flows
in `bootstrap-ui`, `home` and `hosted-auth`; and sites that already await
their own response or request. No sleeps, retries, timeouts or product behavior
changed.

Routine browser tests have no per-test deadline, so a matcher that never fires
stalls its shard. Local validation therefore ran all 53 changed specs with a
temporary `--timeout=90000`: 1007/1007 passed in 15.6m on three workers with
no retries, so every gate matched a request its page makes. TypeScript over
`src` and `tests` reported no new errors, the test-policy and
diagnostic-screenshot script tests passed, and `git diff --check` was clean.
The runner stopped Vite and Chromium; no Docker was used.

## November 9, 2026: colony report readiness without the overview visit

PR #375 run [42678831678](https://github.com/unbought-games/orbit-imperium/actions/runs/42678831678)
browser shard 3/8 failed `colonization success links to a usable colony` inside
`shellFixture`: the bootstrap response completed, but `main h1` did not render
within the assertion deadline on a loaded runner. The failure snapshot contained
the ready overview heading. The other 147 shard cases passed.

No prior repair for this scenario exists in Git history or this audit; the
separate owner Test Czar ledger was unavailable. This is its one repair attempt.
The scenario never used the overview: it immediately navigated to the report.
Both report variants now install the game fixture without visiting the overview
and wait for their report POST with `withFixtureResponse` before asserting
rendered content. No sleeps, retries, timeouts or product behavior changed.
Local validation: all six colonization cases passed with three workers and no
retries. The cross-spec audit of ungated navigations has its own owner.

## November 9, 2026: missile report lazy-response readiness

PR #373 run [42678837519](https://github.com/unbought-games/orbit-imperium/actions/runs/42678837519)
browser shard 6/8 failed `missile inventory launch and reports at 390px`: after
`page.goto` to the impact report, the `Missile impact report` region was absent
for the assertion deadline, although the failure snapshot contained it with the
expected text. The scenario ran 1.2m on a loaded runner; the other 146 shard
cases passed. Earlier runs of the same PR source passed.

Git history and this audit show no prior repair for this scenario; the separate
owner Test Czar ledger was unavailable. This is its one repair attempt, matching
the report-glance repair: the report list and report detail navigations now wait
for their own report POST with `withFixtureResponse` before asserting rendered
content. No sleeps, retries, timeouts or product behavior changed. Local
validation: both viewport variants passed with two workers and no retries.

About 25 other report navigations in fixture browser specs still assert after a
bare `page.goto`. Auditing them is independent follow-up outside PR #373.

## November 9, 2026: retire report-glance after its one repair

The readiness repair above passed locally but did not establish reliability.
PR-head run [42659657516](https://github.com/unbought-games/orbit-imperium/actions/runs/42659657516)
at `8c1de6c83f041e0d7b7f73508e280a8f0449b15c` stalled in browser shard 7/8.
The authenticated live job log and subsequently downloaded log contain successful
completion for all 145 other cases (test numbers 1–146 except 76), but no
completion for `report glances expose historical mission facts in compact rows
on desktop and phone`. Its four neighboring report-glance cases completed.
The last other case finished at 17:04:57 UTC; cancellation at 17:20:39 UTC
ended more than fifteen minutes of no progress. This is failed validation, not
a pass, even though all other PR jobs and automated review passed.

Removed that entire browser scenario under the one-repair rule. It is not
renamed, skipped, recreated, given a longer timeout, or stabilized again.
The previous section records its first failure, history search and repair.
No root cause beyond the stalled scenario is claimed for this second failure.
The four independent delivered-detail/report-tools browser cases remain with
their response gates, and existing report-deletion tests retain row navigation,
keyboard actions, selection and archive interactions.

Retained deterministic protection in report-preview, report-fleet-summary,
combat-report-model and resource-mark tests covers historical report facts,
known/unknown data, names, fleet counts, viewer-relative outcomes and canonical
resource symbols/colors. Added a focused reportListTitle test for selecting the
viewer's participant when another participant appears first, historical reports
without participant/outcome knowledge, and the Contact Lost fallback. The
removed broad visual scenario's exact layout/contrast permutations are no
longer claimed as covered. No product UI changes were needed.

Validation: `8c1de6c8` plus the two test-file diff SHA-256
`cf8d2bdafc760bc2ac42269e5a43e9772a263c41b96197a185fec49b6eee105c` (this audit entry is documentation-only).
All 55 deterministic tests passed in 0.259s. All four retained browser cases
passed in 10.9s after 1.903s module preparation, one worker, no retries or local
runner queue. ESLint, TypeScript and whitespace checks passed. The runner
closed its browser/Vite server and released its port; no Docker was used.

Counts so far: one original integration assertion failure, one post-repair
PR-head stall canceled after inspection, one canceled superseded integration
run, and one failed queue entry removal. The stalled job prepared its runner
from 16:57:54 to 16:58:58 UTC; test execution ran until cancellation at
17:20:39 UTC, followed by GitHub cleanup of its orphan processes. No unchanged
CI retry was requested. The implementation owner retains this repair/removal
and latest-revision follow-through in PR #374; no independent follow-up is
unassigned. Final CI and merge timing are recorded on that PR.

## November 9, 2026: report-glance lazy-response readiness

PR #374 merge-group run [42653338937](https://github.com/unbought-games/orbit-imperium/actions/runs/42653338937)
tested integration `6ea33c8be8f8a3f84472118c403ad73d9a1869e4` over source
`d457faaae7daad25dcb15b76f6178923c727ab97`. Browser shard 7/8 failed
`report glances expose historical mission facts in compact rows on desktop and phone`
at the ContactLost color assertion: after `page.reload()`, the first row's
`strong` element was absent for the assertion deadline. The failure snapshot
already contained the expected Contact Lost row. HTML readiness did not wait
for the lazy report POST or its complete body. The other 145 shard cases passed.

Inspected the scenario, its Git history (including #158, #354 and #365), and this
audit. No prior readiness repair was found for this scenario; #158's separately
named disabled-control repair changed report-deletion.spec.ts, not this test.
The separate owner Test Czar ledger was not available. This is the scenario's
one repair attempt: use the existing `withFixtureResponse` helper before each
navigation/reload, matching the report POST (not the HTML GET), then retain all
existing observable content, layout, focus, color and contrast assertions.

Audited all eight report navigation/reload sites in report-glance.spec.ts,
including the delivered details and responsive tools cases, and applied the
same response boundary to all five scenarios. The PR #374 owner delivers this
common-pattern repair in this chat; no independent follow-up remains. No
product behavior, sleeps, retries or timeout settings changed. Existing
report-preview and fleet-summary unit tests retain deterministic report facts,
missing data, identities and fleet-summary arithmetic.

Validation: source `d457faaa` plus the test-only diff SHA-256
`c13511dd4a72d5a18cc2021837c4bc7553c5b1030f7d9028ada6c5f792b69678` (this ledger entry is documentation-only).
The initial local pass was 5/5 in 23.1s with 2.050s module preparation. Inspection
then tightened the response matcher to POST so an HTML response cannot satisfy
it; final validation passed 5/5 in 23.2s with 1.734s preparation. Both used one
worker, no retries and no local runner queue. The 29 report-preview/fleet-summary
unit tests passed in 0.245s; ESLint and whitespace checks passed. No UI changed,
so the previously inspected defense screenshots remain current.

One remote failed scenario, zero local assertion failures. The first integration
run was superseded when a preceding PR left the queue; its obsolete workflow
42652228544 was canceled to free runner capacity. No blind CI rerun occurred.
The failed shard's runner wait was 17m 2s after scope selection, setup was
1m 22s, browser execution 10.2m, and cleanup/artifact upload about 4s. The UI
runner stopped Vite and Chromium and released its port; no Docker was started.
Final pushed-head and merge-group results are recorded on PR #374.

## November 5, 2026: recovery fixture teardown after its first repair

[Main CI run 42114714101](https://github.com/unbought-games/orbit-imperium/actions/runs/42114714101)
tested `8fcb4dcff5771c10bbce5027fef098ab1c982600`. Browser shard 3/8 failed
`session rotation recovers quietly but a refused action remains explicit
(1440x1000)` with `Error: Test ended.` at `fixtures/responses.ts:59`, inside
`response.finished()`. The scenario ran for 11.318s; the other 140 shard cases
passed. Native checks, all database groups, and the other seven browser shards
passed. The final required-check failure only propagated that browser failure.
The downloaded JSON report contains no assertion failure, retry or attachment.

Inspected Git history and the available repair records, including
[`empire-identity-pr.md`](../verification/empire-identity-pr.md). No separate
owner Test Czar ledger was available in this checkout. PR #353 (`c199b798`) had
already repaired this scenario's response-phase ordering while repairing the
foreground-recovery case. **Removed the failing desktop variant outright** under
the one-repair rule. It was not rerun, renamed, skipped or replaced with another
browser scenario. The passing mobile variant remains.

The shared defect was an unowned promise: the page-lifetime `request` listener
started `request.response().then(response.finished)` for every matching request,
even after the last awaited drain. Its `finally` removed the promise but did not
handle rejection when Playwright ended the test. A new request racing with
teardown could therefore fail an otherwise completed scenario.

The caller audit found exactly two call sites: foreground recovery (both
viewports) and session rotation (now mobile only). This change owns the entire
audit and repair; no independent follow-up remains. For these retained callers,
the helper now tracks `requestfinished`/`requestfailed` events instead of creating
background response promises. It waits for terminal delivery, including requests
started during a drain, removes listeners at page close, and rejects any active
drain on close rather than claiming success. HTTP and rendered-state assertions
remain in the callers. Intentional 503 responses, failed-request handling,
recovery, and action-refusal assertions remain intact. No sleep, retry, timeout
increase or CI deadline was introduced.

Four deterministic tooling tests cover held body delivery, requests arriving
during a drain, concurrent drains, intentional failures, subsequent phases, and
teardown with/without an active drain. Existing coordinator tests retain quiet
rotation, server-deadline recovery and action-admission coverage. Extended the
existing refused-action unit test with a controlled clock to assert that a
healthy refresh preserves its message, sends no second command and leaves no
queued or persisted action. The remaining browser case covers form edits and
rendered error persistence; separate desktop/mobile click-during-recovery cases
remain.

Validation used base `8fcb4dcff5771c10bbce5027fef098ab1c982600` plus the four-file
implementation/test diff with SHA-256
`c82eaedbf49af66a0f98641361f6e544a533be68761197dffa452d52a0e7a108`
(`git diff --` the coordinator test, client-update browser test, response helper,
and response-readiness tooling test). This ledger entry is documentation-only.

- Dependency setup: `npm ci`, 3.99s.
- `make test-tooling`: 129 passed, zero failed, 12.74s wall time. The one existing
  explicit-only Docker isolation test remained skipped; no Docker suite was
  requested or run.
- `npm test -- apps/web/src/client-model/coordinator.test.ts
  apps/web/src/client-model/delivery.test.ts`: 81 passed, 0.708s runner duration,
  1.66s wall time.
- `npm run test:ui -- client-update.spec.ts --workers=3`: all 13 retained cases
  passed on their first attempt, zero retries/skips; 2.155s module preparation,
  13.3s browser execution, 16.39s wall time including runner setup/cleanup.
- `npm run lint`: passed, 5.04s. `npm run format:check`: passed, 7.18s.
  Changed fixture/tooling files were formatted; `git diff --check` passed.
- Local runner queue wait: none. Original CI runner wait after scope selection:
  3s; shard setup 84s, browser step 496s, cleanup/artifact tail 3s. Original total
  workflow elapsed time: 10m 53s. One original failed case; zero local failed
  attempts. No rerun-for-luck, queue entry, queue removal or merge occurred.
- Cleanup: the UI runner exited successfully after stopping its browser and Vite
  and releasing its port. No persistent server or disposable database was started.
  Logs remain locally in `/tmp/orbit-main-ci-*.log`, the downloaded CI report in
  `/tmp/orbit-ci-42114714101`, and the focused browser JSON in
  `test-results/browser-ui/results.json`. Remote main has not been rerun by this
  local repair. No product UI changed; visual validation is not applicable.

## November 2, 2026: creation-only moon expectations

PR #321 CI run 41573755527 exposed two obsolete browser expectations after moon
creation was enabled. The simulator journey expected an operational moon-bound
fleet estimate after entering Dispatch; the creation-only boundary correctly
returned “Moon fleet operations are not available yet.” The empire viewport
case looked for “Planet resources” on all four bodies, including its moon.

Inspected both scenarios and their history before this single repair. The
simulator journey now uses a planet while preserving its hypothetical estimates,
response ordering, draft transfer and authoritative launch rejection assertions.
The existing pure draft test retains observed-moon identity coverage. The moon
browser journey additionally checks that a planet cannot dispatch to its moon;
engine coverage checks both moon quotes and estimates. The empire case uses each
fixture body's exact kind for its resource label and retains all viewport and
content assertions.

The caller audit also found two existing `dispatch-validation.spec.ts` moon
scenarios awaiting `ResolveDestination` or clicking a now-disabled Review
control. Shard 4 remained running because those requests cannot occur in this
release. Cancelled that obsolete run and replaced both waits with explicit moon
identity, blocked-state, no-quote/no-launch assertions. The coordinate-edit case
still switches back to a real colony. No timeout or retry was added. This PR
owns this one repair attempt and focused verification for all four scenarios;
no separate follow-up is left unassigned.

## November 2, 2026: startup lock-isolation checks

PR #319 merge-group run 41563892537 failed
`restart_checks_metadata_without_gameplay_locks_or_reads` at
`bootstrap.rs:235` with `startup waited for gameplay data/locks: Elapsed(())`.
The test wrapped three successful-path startup operations in one 500 ms budget
while four database binaries ran concurrently. Its prior PR-head run passed.
History shows no earlier repair (introduced in `88a55aa`; the later `7e578e6`
change only added enrollment assertions elsewhere in the file).

This is the test's one repair attempt: retain the exclusive gameplay table locks,
universe row lock and successful startup assertions, but remove the aggregate
wall-clock cutoff. Each production operation already bounds lock acquisition,
so forbidden reads or provisioning gates still reject while the locks are held.
No functional lock/statement/network timeout was increased or removed.

Audited neighboring startup checks for the same pattern. Removed redundant
outer deadlines from the explicit-audit gate check in `bootstrap.rs` and the
current-schema migration/readiness check in `migrations.rs`; both retain held
locks and their existing production bounds. Intentional migration cancellation,
coordination, timeout and corruption tests remain unchanged. This PR owns the
repair and focused bootstrap/migrations validation; no independent follow-up is
left unassigned. If the repaired test fails again, remove it under AGENTS.md and
retain the useful deterministic protection at a cheaper layer.

## November 2, 2026: simulator flight fixture authoring

Removed the newly authored `estimates manual hypothetical flights at 1440px`
case after its single repair attempt. The first attempt navigated to a nonexistent
body-scoped simulator route and was interrupted while waiting for a ship input.
After correcting the route to the universe-scoped simulator, its duration
assertion expected `2m 0s`; the actual shared formatter displays `2m`.
No execution timeout or retry was added. The mobile case encountered only the
format assertion failure and passed after that correction.

Retained coverage: the mobile browser case exercises manual planet/moon
coordinates, absent ships, invalid input and unavailable destinations; deterministic
simulation-flight-model tests cover origin/speed changes, coordinate bounds and
stationed-inventory gating; the existing report case covers late responses,
research isolation, report destinations and Dispatch validation. Engine mission
tests prove a hypothetical estimate cannot bypass inventory or fuel at launch.
Desktop appearance is captured during optional visual review without duplicating
the mobile behavior scenario. All new screenshot-only viewport preparation is
inactive when captures are disabled.

## October 31, 2026: independent database groups and eight browser shards

Baseline checkout: `906e18a8d78b49f68f5cd50970407d23f5645551`.
Sampled completed main runs and the current reports PRs (different revisions,
not a controlled benchmark):

| Run | Total workflow | Native job | Slowest browser job |
| --- | ---: | ---: | ---: |
| [main, 41167688116](https://github.com/unbought-games/orbit-imperium/actions/runs/41167688116) | 17m 07s | 16m 46s, including PostgreSQL | 14m 29s |
| [main, 41159434654](https://github.com/unbought-games/orbit-imperium/actions/runs/41159434654) | 19m 26s | 5m 28s, PostgreSQL unselected | 19m 04s |
| [PR #257, 41208029996](https://github.com/unbought-games/orbit-imperium/actions/runs/41208029996) | 19m 38s | 4m 10s, PostgreSQL unselected | 18m 47s |
| [PR #258, 41207718052](https://github.com/unbought-games/orbit-imperium/actions/runs/41207718052) | 16m 47s | 5m 31s, PostgreSQL unselected | 16m 25s |

The latest main run spent 243s in `make check`, then 661s in PostgreSQL
preparation/execution. Database compilation took 153s; the `rules_updates`
binary took 375s and `world_edit` took 249s, both starting late in the
alphabetical Make queue. The slowest cases were the world-edit round trip
(95.6s) and battlecruiser activation/restart (78.2s). These exercise persistence,
real prerequisite chains, replay/audit and both runtime modes; keep that coverage.

Browser tests took 465s, 650s and 787s across three shards on that main run;
PR #257's third shard reached 1,046s. There is no single dominant browser test:
main's report-glance case took 50.6s, missile warfare 35.9–37.0s and selection
audits 26.4–28.4s. Repeated route/bootstrap work across 928 tests dominates.
Native build/lint/unit checks alone were already below six minutes.

Implemented changes:

- Eight native Playwright shards retain all cases, viewports, assertions and
  the three-worker-per-host ceiling. This adds five VM setups to shorten the
  critical path; it trades runner overhead for latency.
- Three database groups run beside native checks. `rules_updates` and
  `world_edit` each start independently; the remaining group automatically
  includes every other binary. Compile only each group's selected binaries.
- Keep Make's bounded execution, serial tests within each database binary,
  per-binary disposable databases and group-specific Compose projects.
- Share the existing trusted-main native dependency cache across Rust jobs,
  retaining its namespace. Only the native main job writes it.
- Extend the aggregate gate and executable tooling regressions to check
  failures/cancellations/skips, exact-once inventory coverage, compilation
  selection, new database suites and isolated cleanup.

The scheduling changes introduced no execution deadlines, retries, test removal,
production behavior or explicit-only acceptance changes. Build, lint, client and
server tests, default/bridge configurations, production homepage checks and
all relevant PostgreSQL/browser tests remain required.

Hosted validation: [run 41209899129](https://github.com/unbought-games/orbit-imperium/actions/runs/41209899129),
revision `39f73930597d7b9af0962cbdebddaf5d90f36010`, attempt 1, passed in
**8m 09s** from workflow creation to completion (14:23:20–14:31:29 UTC).
The following documentation-only commit records that measured implementation.

| Phase/job | Wall time including setup/cleanup | Execution details |
| --- | ---: | --- |
| Native checks | 5m 39s | `make check`: 243s |
| PostgreSQL rules | 5m 46s | compilation 16.7s; 37 tests 246.9s |
| PostgreSQL world | 4m 06s | compilation 16.5s; 10 tests 152.5s |
| PostgreSQL rest | 6m 52s | compilation 159s; 113 tests across bounded parallel binaries |
| Browser shards | 3m 56s–7m 47s | 116 cases each; fixture preparation/execution 167–381s |
| Production homepage (inside shard 1) | 27s | build plus 10 browser tests |

All 928 fixture-browser tests, 160 PostgreSQL tests, 623 native Rust tests,
1,173 client tests and the tooling suite passed. The only tooling skip is the
existing explicit-only Docker isolation test. All database cleanup steps passed,
removing their scoped containers, networks and volumes. Browser runners exited
and lockfiles remained unchanged. Visual validation is not applicable: no UI
implementation changed.

Local validation passed: full tooling (112 passed, one explicit-only skip,
9.21s before the cache-policy regression was added), then all 17 targeted
workflow/database/inventory/policy checks (7.98s) on the final implementation.
The first exploratory run `41209803481` was intentionally cancelled after
identifying the job-key cache miss; it is not successful validation evidence.

This is latency optimization with a compute tradeoff: summed job wall time
increased from 3,159s to 4,492s (about 53 to 75 runner-minutes) in these two
samples. Per-host variability remains visible; this is not a guarantee about
queue delays or cold-cache runs. Further reductions in total work should target
repeated browser bootstraps, with special care for the dev-served hook harness
and anonymous-landing entry tests. PR integration run `41210620800` then found a HUD pagination race against the
newly merged shared-reports engine: returning from detail showed 129 rows where
120 were expected. It is failed validation, despite all other jobs passing.
Integrated base `fc3f68f3f3b2c8ada60a3e90395fd5c067584ba6` locally to investigate.

A controlled browser regression delivered a queued intersection notification
after leaving the inbox and reproduced an unwanted page advance at both 390px
and 1440px. The repair ignores notifications from disconnected observers and
blocks pagination while the inbox is hidden. Both regressions failed before the
repair, then passed five repetitions per viewport (10 tests, 11.4s). They also
verify that later genuine scrolling still loads the next page. The original
pagination assertions remain unchanged.

The original case passed 30 normal-speed diagnostic repetitions (36.1s).
A separate sixfold CPU-throttling probe had eight passes and one initial badge
readiness failure; it was not counted as passing validation or used for timings.
Final normal-speed verification of the original case plus both regressions
passed (3 tests, 4.1s), with desktop/mobile screenshots captured and inspected
in the implementation chat. All 1,183 client tests, lint, formatting and the
production build passed locally after the repair. Browser runners stopped and
released their ports. The latest PR checks verify the pushed repair; their
results are the authoritative readiness evidence.

Run `41211753555` exposed a second delivery window during retry completion:
100 rows advanced to 130 instead of 120. The observer's latest-callback ref
could pick up a new render's limit before the old effect cleaned up. Bind the
observer to a memoized callback for its original page intent, retaining the
inactive-observer guard. The original case and both controlled regressions then
passed five repetitions each (15 tests, 16.3s), with current desktop/mobile
captures refreshed. No pagination assertions were weakened.

Review then identified the hide-before-passive-cleanup window. Observer setup
and retirement now run in a layout effect, using the already-mounted enclosing
dialog when its parent ref has not attached yet. The regression also delivers
notifications through a mutation observer at the DOM-hide boundary. An initial
local layout-effect attempt failed because the parent ref was not yet attached;
the ancestor fallback restored native scrolling. All 15 repeated pagination
cases passed afterward (15.7s), and desktop/mobile captures were refreshed and
inspected again.

### Merge-queue integration

The verified PR head `f9ae18524d3d66df8d9b36674019a4eb41af9920` passed
[full CI in 8m50s](https://github.com/unbought-games/orbit-imperium/actions/runs/41213275927),
including queueing/setup and all 923 fixture-browser cases. Automated review
passed and the actionable observer-cleanup thread was resolved.

Queue integration with PR #259 exposed overlapping repairs to the same HUD
pagination hook and tests. Integrating its queued revision
`7e41993e1ff7638a446179b842909db62bda9d8f` retains its explicitly captured next
limit and latest-render visibility check, together with this PR's disconnected
observer guard. This combination closes both delivery windows with the existing
passive effect; the earlier layout-effect implementation is no longer needed.
Both sets of regressions are retained. The original pagination case and all
three regressions passed five repetitions each (20 tests, 17.4s), with refreshed
and inspected desktop/mobile captures. The new pushed revision must pass PR and
merge-group checks before merging.

The owner then requested clearing the queue and landing CI optimization first.
Removed the queued dispatch/navigation feature changes from this PR's tree,
while retaining the combined HUD fix and all three regressions. PR #259 remains
open with its feature changes intact; it is not being merged through this PR.

## October 24 audit

Audited October 24, 2026, against checkout
`42e03e89afd4e2b813837e4c326f21c87c09d0fe`. Recommendations below preserve
the existing assertions, viewport cases, test selection and isolation.
The diagnostic screenshot change and the first browser optimization pass below
are implemented. CI now uses three browser shards as described in the
[runner runbook](ci-runners.md); the measurements below predate sharding.
Database timing changes and compilation-cache work remain follow-up experiments.

## Implemented diagnostic capture policy

All 113 explicit screenshot call sites in 27 browser-test files/helpers now use
`diagnosticScreenshot()`, which does nothing unless `ORBIT_TEST_SCREENSHOTS=1`.
The 36 spec files use a shared failure fixture. All layout, image-load,
accessibility, route, viewport and control assertions remain in place, including
the catalog helper's image decoding assertions. Named captures retain their
existing paths for visual inspection. The hosted visual smoke script remains
explicitly visual.

An initial experiment with Playwright's native `screenshot: 'only-on-failure'`
revealed an important performance trap in the pinned 1.56.1 implementation:
`SnapshotRecorder.captureTemporary()` in `node_modules/playwright/lib/index.js`
captures pages when contexts close even if the test passed; it then discards
those images. No PNGs in the final output directory does not prove that no
screenshots were taken. That experiment passed all tests but did not improve
local runtime.

The final implementation leaves native capture off. A shared automatic fixture
checks the actual result before capturing open pages, before context teardown.
The two tests that close contexts in `finally` also capture inside their error
handlers before rethrowing the original error. Screenshot errors are recorded
as annotations and cannot replace the original test failure. Failed CI browser
runs upload their output directory for seven days.

Use `ORBIT_TEST_SCREENSHOTS=1 npm run test:ui -- catalog-pages.spec.ts` for named
visual evidence. Routine runs produce no named screenshots on success.

## Screenshot-only validation

Host: macOS arm64, Node 24.18.0, npm 11.16.0, pinned Playwright/Chromium,
three workers. `npm ci` completed successfully. These are sequential single-run
measurements on a shared development host with warm caches after the first run,
not a controlled CI benchmark.

| Browser mode                                     | Command wall time | Result     |             PNG files under `test-results` |
| ------------------------------------------------ | ----------------: | ---------- | -----------------------------------------: |
| Original checkout, unconditional named captures  |           203.24s | 353 passed |                     322 (81,534,411 bytes) |
| Discarded native `only-on-failure` experiment    |           211.04s | 353 passed | 0 retained, temporary captures still occur |
| Final shared failure fixture, named captures off |           200.49s | 353 passed |                                          0 |
| Final fixture, `ORBIT_TEST_SCREENSHOTS=1`        |           208.01s | 353 passed |           Same 322 named paths as baseline |

The final run's Playwright duration was 198.57s; the command time includes Vite
startup and shutdown. The 2.75s difference from the original run is too small to
claim a reliable speedup. The verified benefit is eliminating unconditional
capture calls and about 77.8 MiB of named image output in this suite. This also
shows why larger browser execution improvements matter more than assuming
screenshot gating alone will solve CI latency.

All four runs have the same 353 file/title entries, zero skipped tests and zero
unexpected failures. For the screenshot-only change, a parsed-token comparison against HEAD confirmed every
original assertion and test statement is preserved, apart from capture wrappers,
fixture imports and the two catch/rethrow handlers that retain failure evidence.

The two final modes differ by 7.52s in these individual samples. Treat that as
preliminary local evidence, not a promised CI reduction.

Additional validation on the final changes:

- `make test-tooling`: 85 passed, one existing explicit-only Docker isolation
  test skipped, no failures; 7.26s command time.
- `make test-client`: 521 passed in 60 files; 6.15s command time (4.29s Vitest).
- Strict TypeScript checking of `apps/web/tests/fixtures/test.ts` and its imported
  helper: passed, 1.59s.
- An isolated real-browser probe deliberately failed an assertion: the runner
  returned failure and attached an existing PNG file. Its passing companion had
  no screenshot attachment or named image. Final probe duration: 2.12s. An early
  probe exposed that a buffer attachment alone did not create a downloadable
  PNG, so the helper was changed to file attachments and the probe rerun.
- `git diff --check` and lockfile checks passed. No Rust, PostgreSQL, production
  container or full-system acceptance suite was rerun for this browser/tooling
  change; their audit timings above come from existing CI runs.

Tested base: `42e03e89afd4e2b813837e4c326f21c87c09d0fe` plus the uncommitted
implementation. SHA-256 of the 43 changed/new non-documentation files (sorted
relative path, NUL, file bytes, NUL):
`0c7ede632448900c6886b730d43c6cfbb6cea1b5242d68f26ae1f24fe4b6d880`.

Every browser runner exited and stopped its Vite/browser processes. No Docker
project, database, or server instance was started. Audit logs, JSON reports,
generated visual evidence and the intentionally failing probe artifacts are
retained outside the checkout in `/tmp/orbit-test-audit/`; the probe was not
added to the suite. Lockfiles remain unchanged.

## CI evidence

Sample: the latest 12 successful CI runs available when the audit began,
October 23–24 (five PR runs, seven main pushes). Durations come from GitHub's
job/step timestamps, rounded to seconds. These runs contain different changes;
they are operational measurements, not controlled before/after comparisons.

| Phase                                                | PR median (range), seconds | Main median (range), seconds |
| ---------------------------------------------------- | -------------------------- | ---------------------------- |
| Workflow elapsed, including scheduling               | 600 (495–1681)             | 701 (485–753)                |
| Browser job                                          | 579 (477–810)              | 678 (466–731)                |
| Browser test step                                    | 531 (431–759)              | 630 (425–679)                |
| Native job                                           | 413 (150–430)              | 287 (125–428)                |
| `make check`                                         | 126 (99–142)               | 108 (79–134)                 |
| PostgreSQL compile + integration step, when selected | 225.5 (182–227), n=4       | 167.5 (135–227), n=4         |
| Chromium + Linux dependencies                        | 28 (27–30)                 | 26 (23–34)                   |

Browser execution is the critical path in all 12 sampled runs. The browser job
already runs independently of native compilation. PR and main use the same test
commands and changed-path integration selection; main alone saves the Rust cache.

The 28-minute [latest successful PR run](https://github.com/unbought-games/orbit-imperium/actions/runs/40058054380)
includes a scheduling gap: scope finished at 03:22:54 UTC but the browser job did
not start until 03:37:07 (14m13s). Its browser job then took 13m30s. This is not
28 minutes of tests, and test optimization will not remove that scheduling gap.
The timestamps establish the gap, not its provider-side cause.

A separate [failed PR run](https://github.com/unbought-games/orbit-imperium/actions/runs/40057277147)
reported a real layout assertion mismatch in the 320px dispatch destination:
the Add all button's vertical position was 913.59375 versus 807.59375 for the
cargo boxes. This is not evidence of a timeout or of flakiness; the succeeding
run tested a different revision. Keep the assertion and use failure artifacts
to diagnose such cases rather than hiding them with retries or weaker checks.

Sample run IDs: `40058054380`, `40057634386`, `40056370506`, `40050933592`,
`40049613673`, `40048152055`, `40048027386`, `40047135032`, `40044663798`,
`40044394627`, `40044310849`, `40040046318`.

## Where the time goes

The [main run at the audited checkout](https://github.com/unbought-games/orbit-imperium/actions/runs/40050933592)
passed 353 browser tests in 499 seconds. Summing the per-test durations gives
1462 worker-seconds (three workers overlap, so these are not wall-clock seconds):

| Browser file                | Tests | Summed test seconds |
| --------------------------- | ----: | ------------------: |
| `shell.spec.ts`             |    70 |               291.5 |
| `catalog-pages.spec.ts`     |    65 |               283.0 |
| `resources.spec.ts`         |    41 |               179.8 |
| `bootstrap-ui.spec.ts`      |    34 |               108.2 |
| `detail-playground.spec.ts` |    34 |                61.8 |

The first three files account for 51.6% of worker time. The slowest individual
case is shell route/context/history coverage (16.3s), followed by responsive
catalog coverage (14.1s) and catalog refresh/history cases (13.9s and 13.5s).
In the newer 375-test PR run, the same first three files account for 47.6% of
2229.9 worker-seconds. There is no single giant test causing the entire tail.

On the audited main run, the native job took 362 seconds:

- `make check`: 108s. Tooling plus client testing took about 12s (client Vitest
  itself: 6.33s, 521 tests); Rust test preparation about 54s; Rust test execution
  about 11.5s; Clippy about 10.4s; static checks about 8.7s; web build about 11.5s.
- PostgreSQL startup: 12s.
- PostgreSQL step: 196s, comprising 73.3s compilation and 123.4s execution/setup/
  cleanup across 28 database binaries with `make -j2`.
- Rust dependency-cache restoration: 17s, approximately 721 MiB compressed.
  The log confirms `cache-workspace-crates: false` despite a full cache-key hit.

Largest summed database test durations were rules updates (23.6s), signup
(16.7s), colonization (16.0s), bootstrap (15.9s), world (15.4s) and migrations
(14.0s). Individual database tests still run serially within each isolated
database binary. These totals do not isolate migration, seed, query, or password
hashing costs; profiling is needed before changing their setup.

## Prioritized follow-up experiments

1. **Use two native Playwright shards on separate disposable runners.** Keep
   three CPU-bounded workers per runner, `fullyParallel`, the full test list,
   and the required aggregate gate. Pass `--shard=1/2` and `--shard=2/2` through
   `npm run test:ui -- ...`; no custom scheduler is needed. Require both shards,
   preserve failures, and compare the union of test IDs against the unsharded
   list. For the 499s reference run, ideal balanced test execution is about
   250s per shard plus roughly 60s job setup. The 362s native job would then
   become the floor: an optimistic workflow improvement from 580s toward
   roughly 380s, not a guaranteed 2x speedup. Measure after screenshot removal.
   Tradeoff: duplicated setup/runner minutes and possibly additional queueing.

2. **Avoid extra application bootstraps in pure layout cases.**
   `shellFixture()` always navigates to overview; many tests immediately navigate
   again to their actual target. Allow an initial target path for cases that do
   not assert overview-to-target navigation, and reuse the mounted route across
   viewport changes. Existing catalog tests already do some of this. Preserve
   dedicated startup, routing, deep-link, reload, history and reconciliation
   tests exactly. Instrument setup/navigation versus assertions first; the
   51.6% concentration identifies where to investigate, not the removable share.

3. **Measure Vite serving overhead separately.** The browser runner uses the Vite
   development server and creates fresh contexts. Benchmark its transform/startup
   costs and repeated document loading before deciding between Vite warmup and
   serving a prebuilt fixture app. A production preview experiment must retain
   sandbox routes, fixture interception, routing fallbacks and all assertions;
   include build time in the comparison. Do not assume a production build is
   faster overall or move real-backend acceptance into routine CI.

4. **Improve native compilation reuse once browsers are faster.** Compilation
   dominates Rust execution on a warm dependency cache. Benchmark workspace
   artifact caching or a Rust compiler cache on trusted-main writes, measuring
   restore/save overhead, archive size, and frontend-only versus Rust-changing
   PRs. Simply setting `cache-workspace-crates: true` is not enough evidence:
   confirm the cache key permits fresh main artifacts to be saved and restored
   instead of permanently reusing an old immutable dependency-key entry.
   Keep both default and bridge feature builds; their configuration tests differ.

5. **Profile database preparation and binary scheduling.** Break out migration,
   fixture seeding and execution timings in the slow binaries. The alphabetical
   Make target list leaves `world` (15.4s) near the end; trying expensive binaries
   earlier can reduce the tail while preserving `-j2` and serial per-database
   execution. Compare repeated runs before changing the order. Do not share a
   mutable seeded database or skip migrations in tests that verify migration
   behavior. Increasing `-j2` without CPU/I/O measurements risks making it slower.

6. **Replace deliberate real-time waits only with equivalent clock coverage.**
   The routine bootstrap suite has 1000ms and 700ms waits to assert that recovery
   polling does not happen during/after an in-flight submit. Use controlled page
   clocks only if the same polling window and absence assertions are exercised.
   Do not delete these waits outright. They offer a small improvement compared
   with browser bootstraps and sharding. Explicit backend-retry waits remain
   outside the routine optimization target.

7. **Make the remaining diagnostic video opt-in.** The shell navigation identity
   test creates a context with unconditional `recordVideo` in
   `test-results/foundation-motion`. Its assertions check DOM identity and route
   history, not video frames. Gate the recording for visual inspection while
   keeping those assertions and the held-request cleanup. This is a small,
   separate follow-up; screenshot gating does not disable this video.

Lower priorities: Chromium installation costs only 23–34s and npm installs take
single-digit seconds in this sample. A browser cache or dependency-install
change cannot explain or recover the minutes spent inside tests. Splitting native
checks into more jobs adds setup/cache overhead and does not improve the current
browser-dominated critical path. The hosted smoke script intentionally remains a
visual capture tool. Main's release-image publication is separate from CI tests;
do not remove its exact-main-SHA CI gate or substitute PR evidence for main tests.

## Measurement and coverage contract

For each follow-up, compare at least three runs of the same revision with the
same test IDs, worker/shard count and cache conditions. Record queued time, job
setup, compilation, test execution, artifact handling and cleanup separately.
Retain `results.json` with test IDs and durations for analysis; verify both shards
and retries rather than comparing only successful subsets. Report median and
range, and distinguish total runner-minutes from developer wait time.

Keep all viewport, accessibility, image-load and layout assertions. Keep the
existing integration selection, default/bridge server coverage, PostgreSQL
isolation and the always-run required aggregate check. Leave routine runners
without execution deadlines and explicit system/container/signup suites manual.

## First browser optimization pass

This pass addresses repeated setup and timer work on the browser critical path.
It leaves the database timeout, password hashing, Rust compilation and native CI
job unchanged. In particular, it does not shorten the production OIDC timeout or
assume that database I/O can safely run under a paused clock.

| Change                                                                      | Coverage retained or added                                                                                                                                                                                         |
| --------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Separate HTTP fixture installation from opening Overview                    | Resource and Galaxy fixtures open their actual target directly after installing their endpoint handlers. Shell/navigation tests still use the original ready-overview wrapper.                                     |
| Install catalog layout fixtures before navigating to the target             | The responsive and blocked-decision matrices retain their categories, widths, dialogs and control assertions without an initial Overview load.                                                                     |
| Keep resource ledgers and active-facility details mounted across widths     | All prior viewport and image-loading checks remain. Resource cases return through the real Back link between list/detail checks instead of reloading the application.                                              |
| Advance countdowns with five seconds of normal callbacks, then fast-forward | The intermediate countdown-change assertion, refund icons, completed level and next-level heading checks remain. Hundreds of unasserted intermediate 250ms ticks are avoided.                                      |
| Advance the login-presence polling windows with the page clock              | Both original 1000ms/700ms windows and the no-receipt/no-discovery/no-view assertions remain, including cached-page restoration and eventual refresh.                                                              |
| Parameterize planet routing into four independent tests                     | Research, fleets, galaxy and dispatch each retain legacy redirect, planet switch, reload, unavailable destination and zero-purchase assertions. This is the only change to test identities: one case becomes four. |
| Check 200% text in every catalog category                                   | The old final-category overflow check now runs for all four categories, with additional dialog overflow, Back-link operation and focus-restoration checks.                                                         |
| Record the navigation video only during visual inspection                   | The DOM identity, route history, held-request and cleanup assertions remain. `ORBIT_TEST_SCREENSHOTS=1` also enables this diagnostic video.                                                                        |

An AST comparison of the seven changed source files found no removed original
`expect` call expressions. This is supplemented by the scenario mapping above:
counts alone would not prove preservation of viewport or routing coverage.
The browser suite grows from 353 to 356 cases solely because the four routing
scenarios now have independent identities. No case is skipped, filtered or
retried to produce these measurements, and worker count remains three.

### Repeated measurements

Six full runs alternated the saved screenshot-only baseline and the updated
source: before 1, after 1, before 2, after 2, before 3, after 3. Each used
`npm run test:ui`, three workers, diagnostic capture off, the same dependencies
and warm local caches. No other validation command ran concurrently with these
benchmark commands. The development host itself was shared: a load average of
15.43 was observed on its 12 logical CPUs during the second pair.

| Pair   | Before command wall time | After command wall time | Before aggregate CPU time | After aggregate CPU time |
| ------ | -----------------------: | ----------------------: | ------------------------: | -----------------------: |
| 1      |                  198.79s |                 184.08s |                  1062.95s |                  989.22s |
| 2      |                  259.92s |                 306.40s |                  1098.61s |                 1099.17s |
| 3      |                  194.84s |                 203.87s |                  1030.29s |                 1022.84s |
| Median |                  198.79s |                 203.87s |                  1062.95s |                 1022.84s |

Aggregate CPU time is `/usr/bin/time` user plus system time across child
processes; it is not elapsed time. Playwright itself measured 196.668, 258.574
and 193.243 seconds before, and 182.733, 299.038 and 202.419 seconds after.
The command times include Vite preparation and normal runner cleanup.

**No reliable whole-suite wall-time improvement was established.** The median
was 5.08s (2.6%) slower after the change, with ranges of 194.84–259.92s before
and 184.08–306.40s after. The first pair's 7.4% improvement did not hold across
the repeat runs and must not be presented as a CI speedup. Median CPU time fell
40.11s (3.8%). Keep the full data, including the slower second pair; verify
end-to-end latency on GitHub runners before making a PR/main throughput claim.

The targeted cases improved in every pair despite the host variation. Medians
of per-test elapsed time from the same full-suite reports:

| Case                                                                          | Before |  After |
| ----------------------------------------------------------------------------- | -----: | -----: |
| Research countdown and completion                                             | 3.749s | 0.764s |
| Mine countdown and completion                                                 | 1.860s | 0.713s |
| Resource catalog/decision viewport matrix                                     | 3.156s | 1.420s |
| Active facility across viewport widths                                        | 2.346s | 1.224s |
| Login presence with cached-page restoration                                   | 2.626s | 1.031s |
| Catalog responsive matrix, now with enlarged-text coverage for all categories | 5.581s | 7.484s |

The expanded catalog check costs more because it now verifies three additional
categories at 200% text and exercises their controls. Routing parameterization
also has a tradeoff: median summed routing time increased from 6.527s to 8.792s,
while the longest individual case fell from 6.527s to 2.292s. Its benefit is
independent failures and finer parallel scheduling, not lower total work.

### Verification and reproducibility

- Every baseline run passed all 353 cases; every updated run passed all 356.
  All six reports have zero skipped, flaky or unexpected-failure cases.
  Full file/title inventories differ only by the documented one-to-four route
  split. No test assertion failed during the focused or full validation runs.
- The focused changed-behavior run passed 12 cases (10.92s command time).
- `make test-tooling`: 85 passed, one pre-existing explicit-only Docker probe
  skipped, no failures; 7.19s command time.
- `make test-client`: 521 passed in 60 files; 5.27s command time.
- Strict TypeScript checking of the split game fixture passed (2.91s).
- Visual mode passed the four affected capture/video cases and produced 36 PNGs
  plus one navigation video (10.61s command time). This verification ran alongside
  tooling/client/type checks and is not part of the performance comparison.
- A separate normal-mode navigation run passed in 3.70s command time and
  produced no PNG or video files, confirming that recording is opt-in.
- Lockfile and whitespace checks passed. No production behavior, test execution
  deadline, CI worker count, sharding or integration-selection rule changed in
  this pass. Rust/database suites were not rerun because this pass changes only
  browser test setup and execution.

The tested base remains `42e03e89afd4e2b813837e4c326f21c87c09d0fe` with the earlier
screenshot changes and this uncommitted first pass. The seven-file before/after
snapshot hashes (sorted relative path, NUL, file bytes, NUL; SHA-256) are:

- Before: `d16f8795a218e118bb0b1556e75e2f34cc0f98b77a773cc54efdf55318c220b2`.
- After: `222ac9689e83b24b8d981827ae0f1d701723627ca19720b5bd97b04762050206`.

The full final set of 44 changed/new non-documentation source files hashes to
`3eea7977b08035fe989cb15b220e224b22e1c26cf9c38c07a83b95c8bf246b28` using the same
method. Saved variants were checked before every swap to avoid overwriting any
unexpected edit, and the updated variant is restored in the working tree.
Logs, source snapshots, assertion inventories, JSON results and generated
evidence are retained in `/tmp/orbit-perf-first-pass/`. Each runner shut down
its Vite/browser processes; no database or Docker project was created.

## PR integration

Preparing the PR required merging main at
`46310a352bad22e594114077fbace123d01c2d2a` to resolve conflicts in the density,
galaxy, report-deletion and shell tests. Main's new assertions and report
navigation behavior are retained, including Reports as a fifth independent
planet-routing case. The newly added report-glance spec uses the same failure
fixture and optional diagnostic helper. The integrated suite contains 389
fixture-browser cases in 24 files; 37 spec files use the failure fixture and
121 named capture calls are opt-in.

The benchmark tables above describe their recorded pre-integration snapshots.
They are not measurements of the integrated PR revision; its validation and CI
results are tracked separately on the PR.

## Desktop account menu validation — 2026-11-02

The sidebar account-menu change updates existing navigation coverage for Settings,
logout, keyboard focus, touch targets, long names, and supporter/insignia identity.
The first local command could not start because this checkout had no dependencies;
`npm ci --no-audit --no-fund` completed in 3s.

A newly authored combined scenario, `desktop account menu supports keyboard settings
navigation, dismissal and logout`, was interrupted after 40.1s when it tried to click
the visually hidden route H1 underneath the sticky HUD. Its one repair clicked
visible content. The next run was interrupted after 40.4s when the absolute-positioned
popup detached during scrolling. Removed that new scenario rather than stabilizing
it again. Fixed the product popup to use fixed positioning, matching its sidebar
anchor. Existing touch navigation, long-name/logout, and account-identity keyboard
checks retain the browser wiring protection. No existing test was deleted, assertion
weakened, timeout increased, or retry added.

Adding the insignia fixture initially failed both account-identity viewport cases
(7.4s each): its asset URL did not match the contract's content-hash URL pattern.
The single repair uses the actual bundled free asset's SHA-256 URL. Both cases passed
(2.5s/2.9s; 1.821s module preparation; 3.9s runner time). Profile reloads subscribe to
successful complete responses before checking identity. Screenshot-only scrolling
remains gated by `ORBIT_TEST_SCREENSHOTS`.

Final pre-publication verification on base `d3dab11936a8d9767e41d6673c646aaf2fcac9ea`
plus this change: 18 focused browser checks passed (2.148s module preparation,
15.6s runner time); 18 navigation unit tests passed (0.704s runner time); TypeScript,
canonical lint/format and whitespace checks passed. The browser run logged refused
local API connections during fixture teardown without failing assertions. Desktop
1440×900 and mobile 390×900 captures, plus touch and long-name states, were inspected
and displayed in the implementation chat. Each runner closed its Vite server,
browsers and port lease; no database or Docker setup was used. Remote CI and queue
verification are tracked on the PR, separately from these local timings.

PR #320 review follow-up closes the portaled account menu when the sidebar's
1024px breakpoint is crossed, restoring focus to the visible mobile Menu button.
Settings now composes `Menu.LinkItem` with the router link and only records an
ordinary unmodified navigation as a visit. Five focused browser cases passed,
including both resize directions, Settings activation, keyboard focus and refreshed
identity captures (1.875s preparation, 5.1s runner time). No failed attempts in this
repair round; canonical lint/format, TypeScript and whitespace checks passed.

Full CI exposed two stale account-control selectors outside the initial focused
set: the shared ghost-style check still targeted desktop Sign out, and the dispatch
recovery layout check still targeted the standalone Settings link. Update those
references to Account menu while retaining every style, focus, hit-testing and
layout assertion. Remove the account button's redundant foreground override so
shared ghost hover/focus styles apply. The selector audit found the other direct
Settings/Sign out references are mobile dialogs or connection-error actions and
remain valid. Stopped the obsolete CI run after six browser shards and native
checks passed; the two remaining shards were still running. This is a product-
change selector update, not a timeout/retry repair. Four focused cases passed
(7.163s preparation, 12.6s runner time), including both affected checks and refreshed
desktop/mobile identity captures. Canonical lint/format, TypeScript and whitespace
checks passed; no test was removed and no assertion weakened.

### Unexplained account-identity browser stall

At `609af48f1ac4af1861b31463e3d497d0e909a220`, CI run `41569110377`
job `125697932668` completed 136 of its 137 cases by 03:03:43 UTC on
2026-11-03. Only case 134, `sidebar account identity wraps inside its full-width
menu trigger`, had no result. Cancellation completed at 03:17:19 UTC; the logs
contain no failing assertion or stack for its pending wait. The exact shard
passed all 137 cases locally (1.859s preparation, 2.3m runner time), which shows
intermittency and is not a repair. All other PR jobs and automated review passed.

History: introduced in `1181001` (#235), then adapted to player dossiers in
`906e18a` (#256). This PR updated its obsolete Sign out selector, containment
assertion and profile-response readiness in `669a9ef`. No explanatory failure
stack or prior reliability repair was found in that history or the repository
performance audit; the separate owner Test Czar ledger was not available in the
local workspace/automation inventory. The earlier local failed combined scenario
recorded above was a different, newly authored case and remains removed.

Removed this unexplained expensive scenario under the repository's deletion rule.
Do not rename/recreate it or treat its local green run as closure. Retained coverage:
`player-profiles.test.ts` deterministically checks authoritative identity/tier
refresh and expiry; `runtime-controller.test.ts` and `optional-services.test.ts`
check logout and session cleanup; shell account-identity cases check shield and
supporter containment and keyboard access; desktop touch and breakpoint cases
check menu Settings navigation/focus; mobile logout and explicit login/routing
suites retain session/browser wiring. The inspected 1024×600 long-name image stays
in this chat's local evidence. No timeout, retry, product authorization, or other
case's assertion changed.

After removing that scenario, all 15 remaining desktop-navigation browser cases
passed (2.066s preparation, 12.5s runner time), along with 41 deterministic
profile/session/logout tests (0.534s runner time). Whitespace checks passed;
production source was unchanged by this removal. Runners closed all local resources.

### Unexplained bulk-read browser stalls (PR #326)

At `3d9045d3b7bcfaeb54ec38c301870db4dd44db38`, CI run `41685651722`,
job `126091330296`, completed 137 of 139 cases. Only cases 95 and 96,
`desktop report ranges and bulk read preserve navigation and archive protection`
at 1440px and 800px, had no result. The last other test completed at 17:47:11 UTC
on 2026-11-03. Cancellation was requested at 17:58:58 and completed at 18:00:24;
logs contain no assertion failure or stack identifying either pending operation.
The exact shard passed all 139 cases locally in 2.2 minutes. This demonstrates
intermittency, not a repair. All other PR CI jobs and automated review passed.

History: the scenarios originated in `b1c639f` (#275), with later report action
changes in `ee4e174` (#303) and `0ff7504` (#307). This PR adapted their command
fixture and assertions to atomic read batches and added response-aware navigation.
No prior reliability repair or explanatory failure evidence was found in Git
history or this audit; the separate owner Test Czar ledger was unavailable.
No stabilization attempt was made. The newly added response predicate also
matched the document URL, so it did not establish API readiness, but the logs do
not establish that as the cause of the hang. Removing these scenarios removes
that predicate too; the shared response helper remains unchanged.

Removed both unexplained expensive scenarios under the repository deletion rule.
Do not rename/recreate them or treat a green rerun as closure. Retained protection:
`report-selection.test.ts` covers range selection, one-command batching, filtering,
context validation, refusal, rejection and uncertainty; `report-state.test.ts`
covers atomic receipt reconciliation, stale responses and failure supersession;
engine and PostgreSQL tests cover whole-batch authorization, recipient isolation,
duplicate IDs, replay, vacation access and persistence. Existing report-deletion,
compact report-tools and report-sharing browser scenarios retain navigation,
selection, keyboard actions, archive protection and responsive coverage. Final
inspected desktop/mobile captures remain in the originating chat. No timeout,
retry setting, product behavior or other scenario's assertions changed.

### Quick-build layout assertions before delivered options (PR #326)

At `b54f6fac35b79f1c95289ba6499264d22ac1ade7`, run `41690156497`
failed only `quick build stays inside the row with keyboard and touch-sized
controls at 320px`: `Build Metal Mine level 2` was absent during the 5s assertion,
then present in the saved failure snapshot. Shard 2 completed 138 other cases in
7.3 minutes; all other CI jobs and automated review passed, including shard 7.
The failure occurred on the first post-navigation control assertion, before any
keyboard or layout interaction; HTML load did not establish quote readiness.

History: introduced by `e1af116` (#197). Commit `9780e03` (#311) repaired this
same response-readiness pattern for the separate touch and keyboard scenarios,
but not this parameterized layout test. This is the layout test's first repair.
The separate owner Test Czar ledger was unavailable; Git history and the local
audit were checked before editing.

Reuse `openQuickBuildCatalog` for ordinary quote-dependent entry and implement it
with the shared `withProgressionResponse` helper. Audit covered every caller of
`quickBuildFixture`: submit/progress, affordability, server-blocker, layout,
competing-command, touch/keyboard and acknowledgement cases now await their
matching successful complete response before observable UI assertions. The
intentional gated-options and aborted-options cases retain their distinct
request/error gates. All keyboard, touch-size, containment, submission and
negative/race assertions remain unchanged; no timeout increase or retry was added.
No independent caller work remains deferred.

### Desktop account identity stalled in merge queue (PR #326)

Queue revision `1b65898fc1b00c55eca92b3bfe0c1ff708d7ee42` combined PR head
`30b747d4d9de066f3034c99e9627ed6e1ea775ee` with main `cfe36bc`.
Run `41694784070`, job `126123955968`, completed 137 of 138 shard-8 cases by
18:42:46 UTC on 2026-11-03. Only case 53, `account username appears in navigation
at 1440px`, had no result. The test step had started at 18:37:57; cancellation
completed at 19:11:58 after the heartbeat observed the prolonged stall. No failing
assertion or stack identified its pending operation. All other merge-group jobs
passed. Cancellation removed the PR from the queue; this is the first queue removal.

History: account identity coverage originated in `680b70c` (#14), was extended by
`1181001` (#235), and gained desktop account-menu/insignia checks plus explicit
profile-response readiness in `c56a159` (#320). The preceding audit's unexplained
account-identity stall concerned a different desktop-navigation scenario that
remains removed. Git history and the local audit supplied no explanation for this
scenario's pending wait; the separate owner Test Czar ledger was unavailable.
No speculative stabilization attempt or unchanged retry was made.

Removed only the stalled 1440px scenario and its now-unused desktop branch under
the repository deletion rule. The same named 390px case remains intact. Retained
coverage includes client/adaptor player-profile identity and supporter state,
runtime/session cleanup, the mobile username/insignia scenario, desktop-navigation
account-menu touch targets and Settings navigation, and desktop-to-mobile menu
focus/portal cleanup. The independent desktop-navigation scenario is not a renamed
replacement. No product source, timeout, retry, or surviving assertion changed.

This was the third CI repair round in this PR. Reassessment found all changes
outside bulk report reads are confined to test reliability and its audit: two
unexplained report scenarios removed, quote delivery awaited in an existing
quick-build fixture, and this unexplained desktop identity scenario removed.
No speculative product changes or additional feature scope were introduced.

### Remaining mobile account-identity variant also stalled (PR #326)

At `0158d4b006f85031f270ae95e55250c4ebf0f419`, PR run `41701378152`,
job `126147030648`, completed 137 of 138 shard-8 cases by 19:26:35 UTC on
2026-11-03. Only case 53, the retained `account username appears in navigation
at 390px`, lacked a result. The test step began at 19:21:32; after the next
heartbeat identified the prolonged isolated wait, cancellation completed at
19:41:42. All other jobs and Bugbot passed. This was a PR run, not a second queue
removal. Again there was no failing assertion or stack identifying the wait.

This is the same parameterized identity scenario whose desktop variant was
removed above, with the same `c56a159` profile-response readiness change and no
subsequent stabilization patch. Its local green result on the previous removal
was not evidence of reliability. Removed the mobile variant and imports used only
by that scenario under the unexplained-test rule; did not recreate or rename it.
The two variants' shared scenario is now removed in full. Audit of response-helper
reload callers found no other player-profile reload caller; the separate bootstrap
reload in combat simulation has a different data boundary and no matching failure
evidence, so neither that case nor the shared helper was speculatively changed.

Retained tests cover profile source/binding validation, identity/supporter expiry,
refresh and session cleanup deterministically. The separate shell supporter-claims
case, desktop account-menu navigation/touch and resize-focus cases, mobile menu and
logout cases, and player-profile UI cases retain browser wiring. No product code,
execution deadline, retry, or surviving assertion changed. This additional removal
addresses recorded failure evidence after the third-round reassessment, rather
than expanding feature scope or retrying unchanged intermittent cases.

## Deployment recovery validation (2026-11-03)

- The new deterministic keepalive-only reconnect test exposed initialization
  overwriting the immediate reconnect poll. Queue the initial idle poll before
  opening delivery. The existing healthy-stream test now explicitly opens the
  connection and asserts the new initial reconciliation before its unchanged
  idle cadence/disposal checks. History: delivery tests last changed in #32;
  no previous repair for this scenario was found in this ledger. No retries or
  timeouts were added.
- The new asset-build test initially failed on macOS because Vite resolved
  `/var` to `/private/var`, making the HTML output appear outside the temporary
  root. Resolve the temporary root with `realpathSync` before invoking Vite.
  This is the first repair of this new test; both independent-build identity
  and bundle/metadata agreement assertions remain.
- The new deployment browser scenario was interrupted after 54 seconds while
  awaiting its first overview response: foregrounding schedules a zero-delay
  reconciliation, but the test had paused the page clock without running that
  scheduled task. Its first repair advances one millisecond after foregrounding,
  with the response listener already registered, then awaits the HTTP response
  and visible update notice before advancing to the reload. The unpaused
  cooldown scenarios passed. Existing paused bootstrap recovery callers already
  run their scheduled tasks before awaiting responses; no shared helper change
  is needed. The implementation owner retains this fix in the deployment
  recovery PR, with deterministic controller coverage of the quiet period.
- Final local coverage: 1,328 client tests, 68 HTTP tests, and 124 tooling tests
  passed (one tooling test deliberately skipped). Client execution was 7.21s;
  HTTP preparation 10.66s and execution 16.34s; tooling execution 14.91s.
  Six browser checks passed in 9.2s after module preparation, including real
  reload navigation and manual recovery at 1440×1000 and 390×844. Screenshots
  remain local chat artifacts. A later button-layout correction reran the two
  affected incompatible-data browser scenarios and refreshed their captures.
- Explicit local browser validation used the real Rust server, PostgreSQL and
  production frontend. Same-build SIGTERM/restart recovered in 1.29s without a
  browser reload. A replacement frontend build took 16.66s; after server restart,
  version detection and automatic reload restored the authenticated URL in 3.07s.
  The first direct-server harness attempt incorrectly awaited the proxy's HTTP
  500 instead of a failed TCP request; that diagnostic assumption was corrected
  before successful validation. Both server processes exited and the isolated
  Compose project's container, network and volume were removed. Local setup
  phases preceding the measured builds were not separately instrumented.
- Final bundle inspection found the public recovery notice pulling in the full
  OpenAPI validator through its shared error text. Extracted dependency-free
  contract error definitions; the public shared chunk fell from 586.96kB to
  259.28kB. The production build, 137 affected unit tests (0.85s), and all ten
  built-homepage checks (0.66s preparation, 3.2s execution) passed after this fix.
- Automated review identified successful auth mutations being reported as failures
  when their response advertised a new build. Bodyless 204 responses now still
  announce the update but preserve the confirmed result; login/signup suspend any
  previous account and await readable bootstrap data without credential errors.
  Added deterministic real-adapter logout and login/signup controller coverage.
  All 1,331 client tests passed in 4.46s, followed by lint, formatting and a
  production build. No browser test was added for this state/authorization rule.
- CI run 41755598283 at 2dbad15 failed the two hosted-enrollment retry viewports
  in browser shard 6: `getByRole('status')` matched the new empty update region
  as well as “Joining the current universe.” The source fix retains a primed
  aria-live region but exposes its status role only while a message exists.
  The original enrollment assertions are unchanged. History: the scenarios came
  from #300, with no prior repair recorded here. Audited global status-role
  callers (including Galaxy and action-sheet notices); other callers are scoped
  to their component or text, and the shared inactive-role fix covers the
  affected surface. All 18 recovery/hosted-auth browser cases passed in 21.4s,
  with fresh screenshots and explicit inactive/active status-role coverage.
- CI run 41757041553 at cb612b9 exposed an existing combat-report navigation
  readiness race: the “capture current small combat report” heading assertion
  expired after HTML navigation, while the failure screenshot/error context
  already contained the expected Victory report. The fixture never awaited the
  lazy report response. History (#315 diagnostic gating and #292 participant
  locations) and this ledger showed no prior readiness repair for that scenario.
  Its first repair uses `withFixtureResponse` with the exact API detail URL before
  navigation, verifies HTTP success and complete delivery, then retains every
  content/layout assertion. Audited all three report-navigation sites in this
  file and applied the same boundary to the six combat variants, explosion
  interaction and two shared-redaction cases. No sleeps, retries, deadline
  changes, or screenshot-based readiness were added. The implementation owner
  delivers this shared fixture repair in the current recovery PR.
  All nine cases passed after the exact-API response boundary in 8.8s. The other
  seven CI browser shards, native checks and all PostgreSQL groups passed on the
  preceding head; this was its only failed test. No production code changed in
  the repair.

## 2026-11-05 — Discord #126 connection lifecycle

Isolated base `e8a96d81`; implementation/evidence are in
[connection-recovery-126.md](connection-recovery-126.md). No production mutations.
No CI deadline, routine acceptance job, or scheduled monitor was added.

- Preparation: locked npm install took 3 s (the host default Node 23 emitted engine
  warnings; all validation then used pinned Node 24.18.0). Two-job Rust build took
  122 s. Existing competing browsers/VM workloads were inspected; browser runs
  used one worker. No other task's processes were stopped.
- Baseline deployment/contract browser cases: 6 passed in 11.8 s.
- First focused unit run: 94 passed, 2 failed in 0.697 s. New code unnecessarily
  woke startup delivery and omitted exporting the shared Retry-After parser.
  Inspected test history/ledger and repaired those implementation mistakes.
- First full client run: 1,347 passed, 6 failed in 5.66 s. Five failures were a
  broad helper edit accidentally spreading a nonexistent test variable; the
  sixth was the old connection copy expectation. Removed the stray edits and
  updated that expectation. The affected 72 tests passed in 0.615 s. These were
  explained implementation/edit mistakes, not flaky retries; no tests deleted.
- Subsequent full client runs passed (1,353 in 3.71 s; 1,354 in 3.65 s) as focused
  lifecycle/selector coverage was added. Initial formatting check found one
  unformatted long expectation; formatted it before the final check.
- Desktop/mobile fixture recovery runs: 10 passed in 16.1 s, then 10 passed in
  18.7 s after adding HUD portal/recovery assertions. Module preparation was
  1.745 s and 1.709 s respectively. Existing shell disconnection/navigation
  regression passed in 2.5 s (1.7 s test execution).
- Real local setup initially failed because Docker's default network pools were
  exhausted. Inspected allocated ranges and used a local Compose override for
  `10.253.126.0/28`, scoped to this worktree's disposable project. No pruning or
  changes to competing projects. The second setup succeeded.
- Initial real Rust/PostgreSQL/built-client interruption run: 9.444 s total;
  desktop warning after 615 ms and recovery in 2,517 ms; mobile warning after
  500 ms and recovery in 2,438 ms. Same-build SIGTERM/restart and real browser
  offline/online passed at both sizes with zero document reloads. All script-owned
  browsers and servers exited in its finally cleanup.
- Only final source revision/CI status establishes PR readiness. Exact head,
  refreshed screenshot inspection, final validation, Compose cleanup, and CI
  waiting are recorded in the originating implementation chat. No queue or merge
  was authorized, so enqueue/merge delay and queue removals are not applicable.
- Deeper retained auth-counter inspection found 62 read-unavailable results,
  including intervals near the report. This led to the typed live-rotation
  response; healthy public checks alone were not treated as proof of no failures.
  HTTP tests: 71 passed, 24.0 s execution after 44.15 s preparation. OIDC database
  suite: 12 passed, 1 existing explicit-only skip; 30.70 s compilation, 0.23 s
  warm runner preparation, 6.745 s execution. Its disposable test database was
  dropped by the existing script trap. Clippy passed in 56.67 s.
- The new session-rotation browser case was interrupted after 2.3 minutes: its
  paused clock advanced 1,001 ms, before the first 250 ms tick after the response's
  one-second deadline, so it awaited an unscheduled snapshot indefinitely. Ten
  earlier cases had passed, one was interrupted, and one had not run. History
  and this ledger were checked. The single repair uses normal browser time and
  response-gated recovery; precise deadline permutations remain in unit tests.
  Both repaired viewport cases passed in 8.2 s. No timeout/retry setting changed.
- Audited the added fake-clock sites: only these two new viewport variants used
  that deadline assumption. Existing deployment tests use their own explicit
  reload timer and response gate. No independent follow-up is required for this
  local test-design defect. HUD capture preparation now waits for final opacity
  only when screenshots are enabled; behavior assertions remain independent.
- Latest full client run: 1,362 passed in 3.68 s. Build, lint, format, contract drift,
  boundary checks and Rust formatting passed. Rebuilt the final Rust binary in
  25.84 s after the server response change. Final screenshot/real-service checks
  and PR CI are recorded against the committed revision in the chat.
- Final combined fixture run: 13 passed in 29.8 s (one worker), covering the
  recovery/update/rotation cases and existing shell navigation during failure.
  Final real-service run after the Rust change: 12.191 s total; desktop detection
  638 ms/recovery 1,635 ms and mobile detection 406 ms/recovery 2,447 ms, with
  zero reloads. The script's server/browser cleanup completed. The isolated
  Compose project, container, network and volume were then removed explicitly.
  Screenshots are retained under `test-results/connection-126-evidence` locally.
- PR #348 first head `dd26274f` received one valid automated finding: a prior
  quiet SessionRefreshing deadline made `send` return without feedback. Added
  explicit unsent-action feedback both before persistence and when a concurrent
  deadline starts during persistence; background presence stays quiet. Two
  deterministic tests cover the orderings. Coordinator tests passed (71 in
  0.597 s); both desktop/mobile click-during-recovery browser cases passed in
  3.2 s with a frozen clock and applied-state assertion, never advancing across
  the retry deadline.
- First PR CI run `42051661889` failed two report-cleanup viewport cases because
  they still required the removed literal “Connection lost. Reconnecting…”.
  Downloaded/retained failure artifacts, inspected history and this ledger, and
  updated the expected notice while retaining countdown, explicit retry, portal
  identity and live-region assertions. Both repaired cases passed in 18.8 s.
  Audited all remaining old-copy references: updated the incompatible-data
  negative assertion and the explicit-only malformed-response expectation.
  The full explicit core suite was not rerun; HTTP/unit and fixture schema
  coverage passed. No test was deleted, retried for luck, or given more time.

## November 5, 2026: response-gated shared shell startup

PR #347 queue run `42065953092`, integration revision
`5a143f0cc1e8e79f4994bbc664a4d2808d798404`, failed the existing `Heavy Fighter
submits the selected build quantity` case before reaching manufacturing. Shard 6
job `127380132646` reported no `main h1` within its unchanged five-second UI
assertion in `shellFixture`; the captured page context and screenshot then showed
the expected Empire heading and fully populated overview. The test entered that
assertion after `page.goto` without awaiting bootstrap delivery. This is the
shared missing-response-readiness pattern prohibited by AGENTS.md, not evidence
of a combat or manufacturing arithmetic defect.

Inspected the helper's history back to `88a55aa`, the scenario's history through
`527fdd6f`, `b66dfdaa` and `c9b4f404`, and this repair ledger. No previous repair of
this scenario's startup boundary was found; a separate owner Test Czar ledger was
not available. Its one repair wraps the shared helper's overview navigation in
`withFixtureResponse`, subscribing before navigation and checking successful,
complete bootstrap delivery before the existing observable heading assertion.
The six subsequent document navigations in the Heavy Fighter suite use the same
helper. No timeout, sleep, retry, screenshot readiness, or assertion weakening
was added.

The caller audit found the shared ready-overview wrapper in 47 spec files (48
files including its definition). Its contract already requires successful
startup; intentional loading/error/race tests retain `installGameFixture` and
their own controlled responses. This PR owns the shared repair and its focused
Heavy Fighter/shell verification; no separate common-helper repair is deferred.
Existing deterministic manufacturing quantity, affordability, authorization and
replay coverage remains unchanged. If the repaired browser scenario fails again,
remove it under AGENTS.md rather than applying another stabilization patch.

The failed queue shard passed 142 other cases and failed one; its test step ran
16:37:08–16:46:59 UTC (591s), after preparation from 16:35:34–16:37:08 (94s).
The failure is retained as failed validation. Queue removal and fresh-head/queue
results are recorded in the implementation chat's validation artifact.

Focused validation after the single repair: all 84 Heavy Fighter/shell browser
cases passed with one worker (2.466s module preparation, 2.9m runner). Static
checks passed. The runner closed its server/browser and released its port.

## November 6, 2026: remove the Dispatch fixture's unrelated overview visit

PR #358 queue run `42261264895`, integration revision
`68981c1dea671dfb85aba8d3c440fd8dccfe07ea`, failed
`Dispatch shows available ships with a reversible all-rows disclosure at 390px`
in job `128041648092`. It failed in the shared Dispatch setup's call to
`shellFixture`, waiting five seconds for the overview heading before the test
navigated to Dispatch. The failure artifact already contains the correct Empire
heading and populated overview. The test never reached its ship disclosure.
The PR-head run had passed; that is evidence of intermittency, not a repair.

Inspected the scenario history (`89096d8d`), Dispatch setup/navigation history
(`#346`, `3c8613a1`), the November 5 shared-shell repair above and this ledger.
No previous repair of this disclosure scenario was recorded. Its one repair
replaces the shared Dispatch setup's ready-overview wrapper with the existing
`installGameFixture`. All Dispatch handlers are now installed before its one
navigation, whose existing `withFixtureResponse` still verifies successful,
complete bootstrap delivery before the Dispatch assertion. This removes an
unrelated screen and one full bootstrap from every caller. It does not add a
wait, retry, sleep or timeout, nor weaken any Dispatch assertion.

The caller audit covers every test using this file's shared `setup`, including
both controlled `beforeNavigation` profile handlers. They all require Dispatch,
not Overview; their intended target state and negative/race controls are retained.
The generic `shellFixture` remains for actual shell/navigation tests. This PR owns
the complete Dispatch fixture repair and full-file verification; no independent
follow-up is deferred. Ship visibility and zero-inventory selection continue to
have deterministic coverage in `client-model/ship-selection.test.ts`.

Queue failure timing: runner requested at 17:23:55 UTC and started at 17:24:15
(20 seconds allocation wait); setup completed at 17:25:57 (102 seconds); test step
ended at 17:33:22 (445 seconds). It passed 144 cases and failed one. GitHub removed
the PR from the queue once (first enrollment was 17:23:37). This remains failed
validation; a changed revision must pass PR and queue CI before merge.

Local repair validation: the full Dispatch file ran 105 cases in 1.2 minutes
(1.975 seconds module preparation). The repaired desktop/mobile disclosure cases
and 101 others passed. Two standalone fixtures failed with `ReferenceError:
shellFixture is not defined` after the import changed; this was a repair editing
error, not another intermittent scenario failure. Audited both and converted
their same redundant overview/Dispatch sequence to direct, response-gated fixture
navigation as well. Both passed on their single repair (3.3 seconds runner).
The 13 deterministic ship-selection tests passed in 0.342 seconds. No assertions,
scenario names or timeouts were changed. All fixture servers/browsers stopped
with their runners. Final queue verification follows the new pushed revision.

## November 6, 2026: await self-profile delivery after Dispatch reload

PR #358's second queue run `42266085978`, integration revision
`135135501254a122cbcd6e3a49448e6eca71f67b`, passed the repaired disclosure scenario
but failed `Dispatch origin follows authoritative self identity through loading
refresh and navigation at 1440px`. Job `128058356679` asserted Captain Nova directly
after `page.reload()`. The assertion first saw the expected unresolved “You” state,
then timed out; the captured page context already contains Captain Nova in both
the shell and Dispatch origin. Reload/HTML completion did not establish delivery
of the separately loaded self-profile response.

Inspected this scenario's history back to `89096d8d` and this ledger; no earlier
repair for its profile-reload boundary was recorded. Its one repair uses the
shared `withFixtureResponse`, matching `source.type === 'SelfAccount'`, before
releasing the deliberate loading gate, triggering pageshow refresh and reloading.
It verifies successful complete delivery before the existing identity assertions.
The initial “You” assertions remain deliberately before release; navigation,
stale-name exclusion and layout assertions remain. The caller audit found this
as the only reload in the Dispatch file; both viewport instances receive the
same repair. Other profile tests already have source-specific response listeners.
This PR owns the complete repair; no additional follow-up is deferred.

Both viewport scenarios passed in 4.1 seconds; the 14 player-profile model/adapter
tests passed in 0.231 seconds. No sleep, retry, timeout change, assertion removal
or product change was made. Runners cleaned up their servers and browsers.

Second queue failure timing: requested at 17:55:47 UTC, runner started at
17:56:03 (16 seconds allocation); tests began at 17:57:25 (82 seconds setup),
ended at 18:05:15 (470 seconds), with 144 passed and one failed. GitHub removed
the PR a second time. The changed revision must pass fresh PR and queue CI.

## RCA77 session-refresh coordination and CI follow-through — 2026-11-07 UTC

Orbit PR360 initially tested `f24f67c4159558dd111848c4b266bf4d68d26de7`.
Local real PostgreSQL OIDC coverage passed 13 tests (one existing opt-in provider
cutpoint test skipped), with final preparation 9.70s and execution 8.097s; two
wait-limiter unit tests passed in0.016s. Final storage all-target clippy took4.52s.
One newly added assertion initially failed compilation because StoreError was
unqualified; correcting its name preserved the assertion. Disposable Docker
setup exhausted the default network pools; an inspected non-overlapping
10.253.177.0/28 network was used for this task's own Compose project. No other
containers, volumes or networks were changed.

CI42329970501 passed Rust/unit/static, all PostgreSQL jobs and seven browser
shards. Shard7/job128274052871 failed `incoming fleets and overview arrivals
identify the same supporter` at the exact-text Visitor assertion. Its retained
DOM explicitly contains the correct `Visitor profile details` link and supporter
badge, but the rendered name is split into `Visito` and a final `r` grouped with
the badge. The exact text locator assumes a different DOM structure; this is
unrelated to the server authentication change.

History was checked with `git log -L` and the repository repair ledger. The case
originated in `f4a3dc24` and gained dossier/navigation assertions in `906e18a8`;
no prior repair of these name assertions was found. The separate owner Test Czar
ledger was not present in the available workspace. This is its one repair:
assert the complete accessible profile-link name, retaining supporter, tooltip,
desktop/mobile and navigation checks. The caller audit found the same pattern
in three report-observer assertions; they were changed together. The alliance
role named Observer is not a player identity and remains untouched. The existing
plain-name baseline measurement remains a deliberate typography assertion.

The two affected browser scenarios passed: module preparation2.281s, individual
cases3.3s/4.1s, runner8.3s. No sleeps, retries, timeout increases, UI production
changes or deleted tests. Vite/browser processes closed through the standard
runner. The initial failed CI remains recorded; the new pushed revision requires
fresh CI/review. Queue removals so far:0; merge/queue delay pending.

Second CI run `42331233137` on `5f400ca3` passed the repaired profile scenario,
all native checks, all database jobs and seven browser shards. Shard 1 failed
`public recruitment bypasses bootstrap, exposes only public data and opens the
authenticated alliance route`. The URL assertion began immediately after clicking
Continue and spent its five-second window traversing login and the legacy welcome
entry. The artifact shows the authenticated alliance welcome and application form;
the test had not gated this navigation on bootstrap delivery before asserting the
canonical address. No server authentication code is exercised by this fixture.

History (`68aa2e78`, `9415a56a`, `e8a96d81`) and the local ledger were reviewed.
The public-page fetch already has response readiness, but the authenticated
continuation did not; no earlier repair of that boundary was found. Its one repair
uses the existing `withFixtureResponse` helper around the click, requiring a
successful, completely delivered bootstrap before the unchanged canonical URL and
application-form assertions. The Continue-link caller audit found only this case.
No sleeps, retries, timeout changes, production UI changes or removed assertions.
The focused scenario passed: preparation 2.018 s, execution 1.6 s, runner 2.4 s.
This is repair evidence, not a claim that an unchanged rerun fixed intermittency.
A recurrence of this repaired case must follow the repository deletion rule.

The task's disposable database/container/network/volume were removed after OIDC
validation. All unrelated Docker resources remain intact. Two CI failures and
zero merge-queue removals are recorded so far; fresh CI is required for this push.

Review `PRRT_kwDOVRgPYs60xblI` correctly invalidated the recruitment repair:
Continue first navigates to login and obtains one bootstrap, then the recruitment
entry performs another document navigation and bootstrap for the game. Matching
the first response does not establish readiness of the final welcome route. The
focused pass therefore did not close the demonstrated boundary defect.

Removed `public recruitment bypasses bootstrap, exposes only public data and
opens the authenticated alliance route` under the one-repair policy instead of
making a second stabilization patch or renaming/recreating the scenario. This is
an unsuccessful repair disposition, not another observed CI failure of that case.
Retained deterministic protection: `recruitment.test.ts` checks safe auth return
intent and welcome construction; `router.test.ts` checks canonical/legacy alliance
query and welcome/invitation preservation; `markdown.test.ts` rejects scripts,
embeds and unsafe URLs. Existing PostgreSQL alliance tests enforce the exact
four-field public allowlist without leader/member data, discovery privacy and
public preview/revocation. Existing recruitment browser cases retain desktop/mobile
discovery and invitation-management wiring. No production routing or auth behavior
changed. This removal does not claim an end-to-end replacement for the deleted
multi-document journey.

After removal, the retained recruitment/router/markdown unit checks passed all
14 cases (2.96 s runner duration). The existing public-discovery browser cases
passed at 1440 px and 390 px (2.099 s preparation, 2.0 s runner, individual
0.697/0.413 s). Standard runners closed their resources. No replacement browser
journey was added and the original review finding is addressed by removal.

Review `PRRT_kwDOVRgPYs60xg1v` found a cleanup error in that removal: the remaining
`discovery applications preserve rejected drafts, withdraw and create an alliance`
case still calls `withFixtureResponse`. Restored its import; no second repair or
replacement of the retired journey was made. The remaining caller passed with
2.042 s preparation, 2.3 s execution and 3.1 s runner time. This introduced error
and its correction are recorded separately from the original flaky scenarios.


## 2026-11-07: incident repair PR #359 browser recurrence

Run `42263214249`, head `6f8f0e7d0ca3c5bee82db2fb858e208d2e3ee7dd`,
failed both Dispatch origin/self-identity navigation cases (390px and 1440px)
after reload: expected Captain Nova, received You, then the origin was absent.
The Test Czar ledger records their consumed repair in PR #346 (`9a49645`),
recurrence in PR #358 queue `42266085978`, and a second stabilization in
`8ed04706`. That later green run does not restore the repair budget.

Delete both width variants and their scenario-local profile-response predicate,
per the one-repair policy. Preserve shared fixture response gates and all other
Dispatch scenarios. Deterministic protection remains in
`apps/web/src/client-model/player-profiles.test.ts` and
`apps/web/src/adapters/player-profiles.test.ts`: source-bound identity, refresh,
stale completion, cache invalidation and typed profile request contracts.
No product behavior, network timeout or retry changed; UI captures do not apply.

The existing Test Czar deletion handoff `01a1b220-cc7f-7491-bac6-8a777d0cbf82`
was recorded as waiting for worktree creation through 00:32Z Nov 7. No separate
deletion PR was open at reconciliation. This owned incident repair PR now carries
the required removal; no second chat or edit to that operator's workspace was
created. The PR's final source diff and this record provide the reconciliation
point for the original handoff. Local/CI results are recorded in PR #359 and
incident evidence; the original failed attempt remains counted.


## 2026-11-07: PR #359 queue recurrence after the profile test repair

Protected merge-group run `42343139593`, integration
`71e9aabdbd05dae233bbf79e6264aab3fd0f0544` for PR head `b97597a`, passed all
native and PostgreSQL checks and seven browser shards. Shard 7 failed the
`incoming fleets and overview arrivals identify the same supporter` scenario
at its overview profile-link assertion after reload; 144 shard cases passed.
The retained synthetic DOM subsequently includes the Visitor profile link and
supporter badge. This does not establish a production identity defect.

The RCA77 audit above and commit `bb6d316a` record this scenario's one repair
in PR #360, after run `42329970501`: replace the split exact-text locator with
the accessible profile-link name. The new failure occurs after that repair.
Per the repository's hard one-repair rule, remove this scenario outright; do not
add another response gate, timeout, retry, or renamed copy. `inspectIdentity`,
shared profile fixtures, report identity navigation, Galaxy supporter coverage
and deliberate loading/error scenarios remain in use and unchanged.

Deterministic protection remains in `client-model/player-profiles.test.ts`
(profile refresh, support changes, source identity and stale-response fencing)
and `adapters/player-profiles.test.ts` (source-bound transport contracts).
No product source/UI changed and no new screenshot requirement is introduced.
The original queue failure/removal is counted alongside the initial PR failure;
fresh PR/review and integration checks are required for the updated head.

## November 9, 2026: Alliance PR #362 feedback

Reviewed failing CI run 42434513400 at head 54e6f6fb. Native build/lint/unit checks passed; the separate aggregate “Build, lint and unit tests” gate failed because database/rest and browser shard 1 failed. No top-level CI conversation comments were present.

- Validated Bugbot thread PRRT_kwDOVRgPYs608nmU: welcome retry called the controller directly, bypassing navigation, profile invalidation and recruitment tracking. First submissions, ordinary retries and welcome retries now share one successful-completion path; retry captures the original pending action before the controller clears it. New Join/Apply welcome browser cases verify home destination, resulting board/application list and identical retried command ID/payload after an explicit 503.
- Browser failure `open and closed recruitment and existing membership drive the available controls`: the five-second assertion began after HTML navigation through two route transitions, before both Mine/public data were known delivered. The failure artifact already contained the expected closed-recruitment text. Inspected test history and this ledger; no prior repair to this scenario was found. This is its one repair: a shared response helper registers both required listeners before navigation/reload, then asserts actual content. The scenario's directory transition is also response-gated. Audited the other public-profile caller and applied the same readiness helper to uncertain retry; all original assertions remain. No sleep, timeout change or rerun-for-luck.
- Database failures `alliance_identity::delayed_espionage_preserves_event_affiliation_through_rename_disband_and_sharing` and `alliances::accept_join_create_compete_and_withdraw_all_pending` occurred in fresh schema preparation at the existing ten-second production deadline, before domain assertions. Four cold database binaries started together; resource contention is the working diagnosis. Limit CI database work to two binaries using Make's existing DB_JOBS setting. All binaries share this limit; each still has its own disposable database and serial tests. No production migration/lock/statement timeout, database durability, assertion or suite selection changed. The same first four suites are the local validation batch; CI must confirm the runner-capacity repair.
- Integrated main 901cad85 because GitHub reported a conflict; combined the arrival/loading browser suite entries and regenerated contracts/routes.

Local validation after repair: 4 focused browser tests passed (preparation 4.978s; runner 8.1s); 18 relevant units passed in 321ms; 129 tooling tests passed with one existing skip in 16.510s; full static checks and production build passed (17.94s). All 17 PostgreSQL tests across alliance_identity, alliances, analytics and attack_groups passed with DB_JOBS=2 (compile 30.97s, total 105.64s; alliance suite 46.177s and attack_groups 60.483s). Native runners cleaned up browser servers and disposable databases. No repair validation failures or removals. This chat owns the first repair and its CI follow-through; there is no unassigned independent follow-up. Implementation screenshots remain deferred under the user's standing instruction.

### November 9: unknown Empire alliance membership

Validated the second Bugbot finding, thread PRRT_kwDOVRgPYs61UJl6. An absent/expired player profile was treated like confirmed nonmembership and routed to discovery. Unknown membership now opens Alliance home with the neutral “Open alliance” label; only a delivered profile without an alliance offers discovery. Held-response browser scenarios cover member and nonmember profile arrivals without sleeps or clock assumptions.

Initial new-scenario run: member passed; nonmember failed because the authored fixture sent `alliance: null`, but PlayerDisplay permits an omitted field rather than null. Checked the schema, scenario history and repair ledger: this newly added case had no previous repair. Its single repair omits the absent field and types the fixture with PlayerDisplay. Focused nonmember repair passed (1.9s test, 3.7s runner, 4.148s preparation); initial run was 10.6s with 5.484s preparation. No production workaround or assertion relaxation. TypeScript, scoped ESLint and whitespace checks passed.

### November 9: merge-queue route readiness repair

Queue attempt 1: enqueued 15:59:15 UTC at PR head c4eb74de; merge-group tree 61f2297c, CI run 42650189371. All native and database checks passed. Browser shard 7 failed `public alliance entry keeps its query and hash when resolving the universe name`: the URL assertion started after bootstrap delivery while the lazy Alliance redirect still had work pending. The error records the intermediate /alliance URL; the subsequent failure DOM shows Discover alliances with public-profile loading. This is asynchronous route readiness, not a wrong retained query/hash.

History shows the test was introduced in e8a96d81 with no previous repair; the earlier task only changed its expected destination. Single repair: register membership/public-profile response listeners before navigation and verify rendered content before the exact final URL. Audited the shared bootstrap-only helper callers: the two Alliance history/planet-switching cases now also wait for Mine on initial navigation and reload. Their exact URL/query/hash/history assertions remain intact; non-Alliance cases are unchanged. No sleep, timeout increase, removed assertion or duplicate scenario. The implementation chat owns this bounded repair and its queue verification.

Focused repair validation: all 3 affected cases passed (1.925s preparation, 3.7s runner); whitespace checks passed. The native fixture runner cleaned up. Previous PR-head CI run 42645503712 was entirely green on c4eb74de, including automated review; queue failures are recorded separately and are not erased by that earlier success. Screenshots remain deferred at user request.


## November 9, 2026: PR #382 report identity browser recurrence

Run `42744590303`, head `56d9ba378400f31590daa32ebef67976fc049cfe`,
failed `espionage and combat observations use current public identities without
changing historical facts` in browser shard 7, job `129593612602`. All native
checks and the other browser shards passed. This case failed inside its initial
`shellFixture` overview visit, before any report/profile assertion: `main h1`
was absent during the unchanged five-second assertion. The retained failure
snapshot includes `Empire — Planet [1:371:12]` and the fully populated overview.
The shard passed 147 other cases and ran for 10.0 minutes.

Inspected Git history, the failure PNG/context and the RCA77 entry above.
Commit `bb6d316a` already repaired this report scenario's three profile-name
locators as part of the same repair of incoming/profile observations in PR #360.
That entry records the two affected scenarios passing; a green pass does not
restore the repair allowance. Remove this recurring scenario under the hard
one-repair policy, with its now-unused `inspectIdentity` helper and type imports.
Do not rename it, add another stabilization or increase a timeout.

Retained deterministic coverage lives in `client-model/player-profiles.test.ts`
(refresh, supporter expiry, current identities versus older observations and
session fencing), `adapters/player-profiles.test.ts` (bound source contracts)
and `features/report-preview.test.ts` (historical names, facts, uncertainty and
public identities). This is not an end-to-end replacement for the deleted
three-report browser journey. Remaining Galaxy, bot/profile refresh and identity
alignment browser tests retain their interaction coverage and diagnostics.

This is the already documented unnecessary-overview-startup pattern. Audited the
remaining callers in this file: Galaxy exercises navigation from overview,
rankings/profile refresh installs fixtures directly, and alignment retains its
existing setup. No shared helper or deliberate loading/error/race case changed.
This PR owns the deletion, retained-suite validation and follow-through; there
is no separate deferred repair. No product source or UI changed in this step.

After removal, all 32 retained deterministic cases passed in 0.289s and all four
remaining profile browser cases passed (2.248s module preparation, 5.8s runner;
individual cases 2.2s, 2.2s, 2.5s and 4.8s). The runner closed Chromium/Vite and
released its port; no Docker or database setup was used. The original CI failure
remains counted; the new head still requires fresh CI and merge-queue validation.


### 2026-11-10 alliance presentation — new component cases retired

Owner: alliance identity/recruitment implementation chat, branch
`emick/alliance-identity-recruitment` (base `ea180d7f`).

The new desktop/mobile cases `alliance templates retain invitation and gallery
content without overflow at 1440px` and `... at 390px` were removed under the
one-repair rule. Initial execution stalled on an exact label selector: the select's
accessible combobox name was Template, while its wrapping label text included the
option text. Inspected the rendered page, interrupted the task-owned runner, and
made one repair to use the role/name selector. The next run failed both cases on
an unscoped exact-text assertion matching the draft textarea and rendered paragraph.
This was a test defect, not a product regression or infrastructure incident.
No timeout increase, stabilization patch, or renamed browser replacement was used.

Retained content, gallery, and private-data projection protection at deterministic
model/static-render boundaries in `presentation-model.test.ts`. Actual responsive
layout is inspected and captured in the implementation chat. The separate passing
preview interaction case retains native dialog, unsaved content, Escape, and focus
restoration coverage. Existing alliance component cases passed (23 total including
the preview case in the second run). Application editor/arrival journeys remain
separate integration coverage; the implementation chat owns their validation.

## Alliance PR routing expectations — 2026-11-10

PR #390 at `d29847f3`, CI run `42945292507`, job `130276602039`, failed the two
Alliance viewport cases in `planet-page-routing.spec.ts` at the removed Selected
body selector. This is an obsolete interaction expectation following the approved
removal of the alliance planet/resource bar, not a timing failure. The first
update retains legacy route/query/hash normalization, reload, absence of the bar,
and no-command checks. In-place planet switching/history stay covered for the
other four destinations; that interaction intentionally no longer exists inside
alliance pages. Both updated cases passed locally in the 20-test routing/arrival/
recruitment run. No retry, wait extension or selector fallback was introduced.

That run also exposed a product defect in the new incoming-threat fleet link on a
planetless account. The account-pages test was retained unchanged; guarding the
planet-only link fixed it. The final affected run passed 20/20 in 13.7 seconds.

## November 11, 2026: Community rewards initial CI repair batch

PR #394, revision `e3a22bee`, run `43121596082` reported four failed jobs.
These findings are distinct and do not establish infrastructure failure:

- `adapters/player-profiles.test.ts` retained the previous reader header assertion.
  Update the exact expectation to insignia reader 5 and rewards reader 1, preserving
  the binding/CSRF and no-subject/no-credential assertions. No earlier repair for
  this assertion was found in its file history or this ledger.
- Four alliance component cases exposed a newly introduced production dependency
  on GameSession inside the previously props-driven InvitationSettings. Move the
  optional rewards link content to the live screen's composition boundary and
  pass it as a slot through Settings. Keep the isolated fixtures and assertions;
  do not install application sessions/network clients merely to silence them.
- Both new rewards journeys could mistake the prior intentional 503 completion
  for the later successful refresh. They waited for response headers rather than
  complete delivery before changing the fixture policy. Their first behavioral
  fixture repair uses the shared request-finished boundary with an expected error
  status, then matches successful recovery explicitly. No sleep, timeout increase,
  retry or screenshot-dependent readiness. Prior routing failure was a product
  defect; earlier retired named-editor scenarios are separate and remain retired.
- The existing empty-color-group browser cases caught a production accessibility
  regression: the visible guidance lost its aria-describedby association when
  color controls became shared. Restore that association for both native color
  inputs and named-dye selects, with unique IDs. Preserve the browser assertions;
  add cheap static semantic coverage for the shared control variants.

Audited explicit failed-response waits in client-update, tutorial and alliance
journeys: those callers await response.finished before their corresponding state
transition; the rewards case omitted that delivery boundary. The new helper keeps
existing success-only helpers strict and gives intentional errors an explicit
status assertion. No broad fixture rewrite or test deselection is included.

This batch is source-ready with formatting/diff checks only. Focused client,
component and browser execution, screenshot spot checks, and CI verification are
pending the coordinator's validation slot. Neither the previous local green run
with optional captures nor an unchanged retry closes the known rewards test race.

### Initial features shard 1: alliance catalog fixture contract

The same run's job `130863238872` was canceled as superseded after 122 of its
123 selected tests completed. The full log identifies missing test 36 as
`alliance presentation previews unsaved edits and publishes them through the real
editor`, not the mobile atlas case. Desktop atlas was test 123 and passed; mobile
atlas was outside this shard. The last completed test alone was misleading.
No failure artifact was uploaded for this canceled job. Its exact pending action
was not captured, so cancellation remains incomplete validation rather than an
assertion failure or proven runner incident.

Source inspection nevertheless establishes a fixture contract defect introduced
by this PR: the editor now requests `/api/alliance-presentation/catalog?alliance=…`,
while both the recruitment fixture route and its response listener matched the
old URL ending at `/catalog`. The route therefore misses the request, and the
listener cannot complete. First explained repair: match the catalog pathname and
verify the expected alliance query parameter in both places. Retain all preview,
command, revision, public projection and content assertions. An audit found these
were the only fixture route/listener callers of that endpoint. History points to
PR #390 (`fba82df4`); no prior repair of this application journey was found in its
history or ledger. The separately retired presentation component cases remain
retired. No timeouts, retries, atlas changes or test deselection were added.

Evidence: initial PR head `e3a22bee`, CI merge revision
`bc4653ff4f749b639d2f83ab1b4bd805caea1844`, run attempt 1. Bundle preparation was
8.210 s; browser runner started 23:42:12 UTC, last completion 23:45:20 UTC,
cancellation 00:02:41 UTC. Validation of the repair belongs to the coordinator's
serialized browser slot; collection-only inspection is not a passing test run.

### Treatment component media setup type correction

Required `make check` at `d75dff21` passed 131 tooling, 1,809 client, the 791-test
main Rust group, 50 bridge tests and 10 storage-library tests, Clippy, Rust
formatting, ESLint and source formatting. Component typechecking then rejected
`test.use({ reducedMotion: ... })` in the new treatment gallery: reducedMotion is
not a top-level fixture option in the pinned Playwright version. File history and
ledger show no earlier repair of this case. Its first correction uses the supported
`page.emulateMedia` API before mounting, matching its existing reduced-motion
transition and other component callers. All interaction and appearance assertions
remain. This was a typecheck failure, not an observed browser assertion failure.
The failed full command took 304.63 seconds; remaining static/build checks and the
affected component case must pass before qualification.

### Game invitation hosted recovery: first fixture repair

At `b6807216` plus the uncommitted hosted-entry follow-up, focused browser
qualification passed its first ten cases, then waited indefinitely in the new
1440px hosted admission-failure case. Task-scoped interruption retained the stack
at `withFixtureResponseStatus` / `requestfinished` and a screenshot showing the
correct closed/full recovery UI with enabled Try again. This is incomplete
validation, not a passing run or an evidenced provider/runner outage.

The fixture returned a bare status-only 403. The pinned Playwright fulfillment
implementation supplies Content-Length only for a nonempty body; unlike the
successful 204, a 403 permits a body and this response never reached the shared
finished-delivery boundary. The real endpoint returns a JSON problem response.
First explained repair: provide that complete problem body, retaining the 403,
request-finished boundary, configured-universe assertion and recovery controls.
The same enrollment fixture in hosted-auth used the same bare 403 and receives
the common correction. No timeout increase, hidden retry or assertion removal.
History/ledger inspection found no prior repair of the new scenario. If it fails
again as a fixture defect, retire it under the existing rule rather than stabilize
it again. Browser setup was 4.704s; the interrupted run passed10, interrupted1,
left18 unexecuted, and took approximately2.1min. Source qualification continues.

Full qualification at the hosted follow-up passed131 tooling,1822 client,
793 main Rust,52 bridge and10 storage-library tests, Clippy and all static checks.
The final app typecheck rejected the new anonymous-bootstrap test mock because
its unannotated vi.fn return widened the protocol literal from1 to number.
This was a type declaration defect, not a browser/product assertion failure.
Its first correction types the mock with RuntimeDependencies['readEmbedded'];
the actual anonymous fixture and fresh-session assertions are unchanged.
The failed Make command took209.70s. Rerun the affected unit file and web build;
do not count the initially failed command as passing or repeat unrelated green
checks to conceal its outcome.

The final optional capture pass then exposed two defects in the separate hosted
success cases (both widths), after their behavior-only and first capture runs
had passed. Added capture preparation waited for all images, including offscreen
lazy images; during that wait the legitimate 30-second background retry exposed
a fixture CSRF mismatch. Initial no-membership bootstrap used invitation-csrf,
while enrolled fallback bootstrap used fixture, yet the route asserted the former
forever. Real enrollment does not rotate the authenticated session's CSRF.
First repair of this success-case family: use the same fixture CSRF before/after
enrollment and decode only eager public hero images during optional capture.
The exact CSRF assertion remains; no broadened accepted-token list, timeout,
sleep or retry is added. Capture preparation is absent when disabled. This run
passed6/failed2 in1.1min and is retained as failed validation. The separate closed
admission case's earlier repair count is unchanged; no scenario was renamed.

## November 12, 2026: Rewards account navigation

The new `rewards opens from account navigation` cases (1440px and 390px) cover
keyboard activation/desktop popup closure and touch activation from the last
mobile Account section. They also assert Rewards is absent from primary desktop
navigation and mobile Community. Tested on `67c1c846` plus the local navigation
changes; no CI run or publication.

Initial run: two assertion failures because the new expected link omitted the
existing selected-planet `?body=00000000-0000-4000-8000-000000000005` context.
This was a test expectation defect, not a product routing defect. Both new cases
consume their one repair: retain the exact pathname and selected-body query in
both link and destination assertions. No prior repair exists for these new cases;
the older reward choice/delivery journey repair history remains unchanged.

After that correction, both passed (bundle preparation 4.698s; browser runner
4.0s; individual cases 1.7s/1.6s). Initial preparation was 5.115s and failed cases
6.7s/6.4s. No queue wait. Desktop 1440x900 and mobile 390x900 captures were inspected.
The runner cleaned its temporary bundle and server. Navigation model/icon tests
passed 3/3, and focused ESLint and diff whitespace checks passed.

Rewards Refresh-button removal follow-up: the existing reward choice/delivery
journey now uses response-gated browser reloads for its unavailable and inactive
states, matching the remaining user action. It still checks automatic post-claim
updates. Both desktop/mobile cases passed first attempt (preparation 5.939s;
runner 8.2s; cases 3.9s/3.4s), with no new repair. The final header screenshots at
1440x1000 and 390x1000 were inspected. Focused lint, formatting and diff checks
passed; temporary fixture server and bundle were cleaned by the runner.

## November 12, 2026: Correct the remaining body-query routes

Correction to the Rewards account-navigation entry above: accepting the selected
body query as the expected URL was an incorrect product-contract decision. Menu
was left as a query-based exception in `e8a96d81b`; Rewards added the same pattern
in `e3a22bee3`. The owner confirmed all selected-body destinations must use paths.
The source defect is now fixed in `routeTarget` and `GameShell`, with canonical
Menu/Rewards route files. The browser expectations now enforce the corrected
product contract; this is not a stabilization repair or reset of prior history.

AGENTS.md now requires body-path links on every game destination. The deterministic
router test enumerates all page destinations. Ordinary fixture/acceptance URL
examples were migrated across the repository; only deliberate legacy
normalization/rejection cases retain body query inputs. Existing inbound
compatibility still validates access and removes the query before rendering the
canonical destination. Historical evidence above remains intact.

Validation at `67c1c846` plus this local cleanup diff:

- Six focused client files: 47 passed, 1.74s runner duration.
- Focused application routing/navigation/rewards/tutorial: 25 passed; preparation
  5.554s and browser runner 54.2s, one worker, no queue wait or failed cases.
- Coverage includes legacy normalization, foreign-planet rejection, all existing
  account pages, Menu/Rewards world switching/history/reload, desktop/mobile
  navigation, selected-body links, reward claim/reload recovery, and Alliance
  under beginner More. Renown CTA destination and initial viewport visibility
  are checked at desktop and mobile sizes.
- Desktop/mobile Rewards and beginner More screenshots were inspected; earlier
  account-dropdown/mobile-menu captures were refreshed on the final routes.
- Full frontend lint and formatting, Rust formatting, and diff checks passed.
- Disposable browser bundle/server were cleaned by the existing runner. No
  acceptance stack, database, or other chat's processes were changed. The broader
  explicit acceptance suites were not run for the mechanical URL-example edits.
- Final `npm run build` passed, including the full app TypeScript check and
  production/prerender bundles. Changes remain local and unpublished.

## November 12, 2026: cancelled BEGIN fixture

New `pools::cancelled_begin_does_not_poison_shared_store_refresh_pool` initially
allowed an unused second connection slot. The same-backend assertion failed
because acquisition could open another connection before the cancelled one had
returned. No prior test history exists. Its one fixture repair reserves all other
slots, retaining the actual cancellation gate and backend identity assertion.
Both constructor cases pass and fail with SQLSTATE25001 when the protection is
removed. No sleeps, retry loop, timeout increase or assertion removal was used.
See [verification](../verification/cancelled-transaction-begin.md) for timings,
known-broken execution and retained transaction/commit/rollback coverage. If the
repaired fixture fails again due to a test defect, follow the one-repair rule;
product regression failures remain actionable and do not justify deleting it.

## November 12, 2026: PR394 main integration

After merging main6017f308, full Clippy/all-target compilation found the new
`game_invitations` HTTP fixture omitted main's new optional `HttpConfig.account_url`
field (E0063 at the fixture initializer). This is an integration compilation
error, before database test execution, not a flaky assertion. Add explicit None,
matching this fixture's no-external-account-link configuration. No behavior or
assertions were removed; retain this failed attempt with the final qualification.

## November 12, 2026: canonical report URLs expose overbroad lunar mocks

PR394 head d89dcf8d, CI run43289492445 attempt1, feature jobs131431839679 and
131431839801 failed four expanded cases: both widths of `delivery reports retain
lunar destination links at shared coordinates` and `shows planet and moon together
and opens the creation notice and combat outcome`. Each failed in the report
mock with null request_id, followed by aborted document navigation.

The canonical body-path migration removed the old query suffix. The two mocks
used `**/reports/<id>`, matching the HTML GET as well as the intended API POST.
This is a fixture URL-boundary defect, not a game regression or infrastructure
outage. File history and this ledger show no earlier failure repair for these
scenarios; #378 added response-aware navigation as a coverage migration.

One repair: constrain both mocks to `/api/v4/universes/*/reports/<id>` and use
withReportResponse in the moon-creation loop so the navigation gate also requires
the POST response. Keep all lunar identity, coordinate, report and layout checks.
No sleeps, timeout changes, retries or weaker assertions. These cases consume
this single fixture repair and retain their existing names.

The report-mock audit found these two bare detail patterns. Other private report
mocks are API-prefixed; report-sharing's bare `/reports/shared/<token>` handler is
intentionally an HTML metadata fixture and stays separate from its API mock.
Future private report fixtures must constrain the API path, not only a suffix
that a page route can share. This originating lane owns the repair and exact-head
CI follow-through; raw failed job logs and artifact IDs are retained with the
publishing evidence.

The four affected desktop/mobile cases passed locally after this repair (9.4s
runner duration, one worker). The temporary fixture bundle/server were cleaned
by the installed runner. Production code and visual captures are unchanged.

### Invitation card alignment: initial assertion repair (2026-11-12)

The new `invitation_card::tests::visible_identity_lines_center_on_the_insignia`
assertion initially compared flattened glyph coordinates before their parent text
transform with the canvas center (`two-lines: -48.84..45.228`). This was a test
coordinate-space defect, not a renderer failure. Inspection of usvg's text bounds
API established that flattened glyph bounds need `text.abs_transform()` to reach
canvas coordinates. The first repair applies that transform before checking the
fixed insignia center and available bounds. No prior repair appears in the card's
history or this ledger. Deterministic renderer coverage retains absent, blank,
three-line, and fitted long-name cases; no browser test was added.

Verification: base revision `8f98e7a7747f32ac57fe060b5a26c6aec3f520a1` plus
uncommitted invitation renderer/test changes. `make test-http`: initial build
37.54s, execution 28.115s (84 passed, one new assertion failed); repaired build
4.34s, execution 25.991s (85 passed). Local runner queue wait was not separately
measured. `cargo fmt --all --check` and scoped Clippy with `-D warnings` passed
(Clippy 15.13s). Production-rendered PNGs were inspected in a local browser at
1280×800 and 390×844, covering two and three identity lines; the fitted long-name
PNG was inspected separately. No deployment or external unfurl cache check was
performed. The temporary preview server and browser were stopped after capture.

## November 12, 2026: fleet endpoint labels

PR #407 head `15333669`, run `43354543718` attempt 1, feature job
`131653521032` failed `active fleet routes show current public names and fit a
phone`. It expected the old text row below the manifest after the same
coordinates moved to the shared route. The local repair checked titles on the
card and matched both the visible route and the collapsed flight schematic.
The strict locator failed and the test was removed under the one-repair rule.

The fleet-summary unit test checks both confirmed endpoint names and coordinates,
including a renamed destination. Existing fleet movement and mission schematic
browser tests retain narrow viewport geometry, and coordinate navigation is
covered on the mission card. The removed test was the only browser case that
combined two 40-character names with the expanded schematic.

PR #407 merge-group `db7c2064`, run `43358001317` attempt 1, feature job
`131665630098` failed the 390px Empire briefing shortcut case on horizontal
overflow. The fixture has zero fleets. Scrubbing the existing briefing shortcut
animations in Chromium measured up to 393px of document width in a 390px
viewport. Hiding the icon reduced it to 390px. Moving the mobile shortcut 10px
inward kept document width at 390px across the same animation samples. The
browser assertion and its test history are intact. Both briefing viewports and
the responsive Empire overview passed locally (4.55s bundle preparation and
14.4s browser runner). The temporary diagnostic was removed.

Review of `29573120` identified the 8px shell gutter at 320px. The existing
shortcut check reproduced 3px of overflow when its animations were held at the
glow's peak. The inset now accounts for the shell gutter, and the browser check
asserts zero overflow at that phase on the narrow viewport.

## November 13, 2026: retire two unexplained overview-startup failures

PR #415 head `c2330b6d91785505b5e96def85e9c8586f0f6cc4`, run
`43476074871`, features shard 4 job `132060393826`, failed these existing
`planet-names.spec.ts` cases in `shellFixture` before their tested interactions:

- `completed rename stays closed after its command leaves recent history`
- `ghost controls share default, hover, focus, pressed and disabled styles`

Both exhausted the unchanged five-second `main h1` assertion after bootstrap
response delivery. Both retained snapshots show the expected ready overview.
The artifact is `browser-failures-43476074871-1-features-4` (ID `14063162845`).
This resembles the previously documented shell-startup symptom but does not
establish an infrastructure incident or a specific repairable scheduling cause.
Inspected the source, screenshots/snapshots, history through `593e7454`,
`88d685d3`, `6292946b` and `41d4ec91`, and this ledger, including the November 5
shared-bootstrap repair. No scenario-specific prior repair was found; the
separate owner ledger was unavailable. Per the unexplained-failure rule, removed
both cases without unchanged retries, sleeps, timeout increases or replacement
browser scenarios. The other two rename browser cases remain.

Retained deterministic coverage: `features/planet-name.test.ts` validates names,
presence binding and pending/reconciled rename selection;
`client-model/coordinator.test.ts` covers successful-command history pruning
without dropping unresolved commands. These do **not** replace the deleted React
editor-close-after-pruning wiring assertion or the exact CSS hover/focus/pressed/
disabled/forced-colors matrix; that browser coverage is explicitly lost.
No production renaming or button behavior changed.

The shared helper's consumers were audited by the November 5 repair above. This
failure supplies no new proven common cause to patch in that helper. The current
PR owns these two retirements and verification; no speculative shared repair is
deferred. The failing shard passed 112 cases and failed two in 4.0 minutes;
runner allocation/preparation timings were not retained separately. No queue
removal occurred: this was PR-head CI before enrollment.
Local verification after retirement: 74 deterministic rename/coordinator tests
passed (699ms); both remaining rename browser cases passed (4.793s bundle
preparation, 4.3s runner, no queue wait). The runner cleaned up its preview and
browsers. `git diff --check` passed. Fresh PR/queue CI remains required.


## November 13, 2026: Galaxy truncation retires previously repaired moon tour

PR427 head `c2bb746cc095eec7bdeaba05eab70fce01f199f4`, CI run `43547568226`,
job `132302491680` failed both 1440/390 variants of `shows planet and moon
together and opens the creation notice and combat outcome`. In its inner 320px
viewport, the test compared the moon control at x140 with the un-clipped inline
text span ending at x145.828. Artifact `14095335744` shows the rendered player
name correctly ellipsized before the moon: this is a geometry assertion defect,
not a visible overlap or infrastructure failure.

The November 12 canonical-report-URL entry above records this scenario's one
previous repair in PR394. Per the one-repair rule, delete both expanded cases;
do not repair the locator in that broad application tour or recreate the tour.
Retained coverage: the existing object-actions component cases measure the visible
profile link against the moon control at 320/1280px and preserve 44px targets,
object menus, diameter and target kind. Traffic component cases retain ordering,
no overflow and stable geometry. Deterministic `report-observation.test.ts` covers
creation-notice diameter/coordinates/content without exposing body IDs;
`moon-creation-summary.test.ts` retains combat success/failure and lunar preview
semantics. Engine moon tests retain atomic creation, both bodies at one location
and report delivery. Remaining `moons.spec.ts` cases retain moon selection,
canonical facilities navigation and eligibility; coordinate-links and moon-fleets
retain report/coordinate routing. The retired notice-to-facilities click is not
recreated as another browser tour.

Validation: 31 deterministic cases passed (1.18s total), 5 component cases passed
(5.023s preparation / 7.3s runner), and both remaining moon application cases
passed (5.530s / 7.7s). Formatting, focused lint and component typecheck passed.
No production changes or screenshot refresh required for this test disposition.
## November 13, 2026: retire unexplained Large Shield Dome overview startup failure

PR #418 head `693d539253c3de9e20950cc04a1c875893ed02c0`, merge-group
`402c3e5e1e12e1755c934d7f7b2ae7435155e13e`, run `43495872556` attempt 1,
features 2/6 job `132128815339`, failed
`Large Shield Dome shows requirements and artwork and enforces its own limit at 390px`.
The `catalog-pages.spec.ts` setup exhausted its unchanged five-second
`main h1` assertion after successful bootstrap delivery, before visiting Defense.
The retained DOM snapshot includes the expected `Empire — Planet [1:371:12]`
heading and populated overview; its screenshot also shows the ready overview.
Artifact: `browser-failures-43495872556-1-features-2`, ID `14072137118`.
The shard passed 110 other cases; bundle preparation took 8.021s and the browser
runner 3.7m. There is no evidence of a failed external service or a product defect.

Inspected the test, helper, artifact and history from introduction `1ac74c72`
through shared readiness/migration edits `6292946b`, `0c235fd6`, `7b2fa061`
and `27b48438`, plus this ledger's prior overview-startup failures. No
scenario-specific repair was found; no separate owner ledger was available.
The evidence does not establish a repairable cause. Following AGENTS.md's
unexplained-failure rule, removed the case and its exclusive catalog fixture
without retrying unchanged, changing timeouts, or recreating the browser journey.

Retained coverage:
- `features/progression/options.test.ts`: both dome types independently account
  for completed inventory, queued work and bulk quantity in local capacity checks.
- Engine `progression.rs`: `large_shield_dome_checks_completed_prerequisites_resources_and_bulk_orders`,
  `shield_domes_have_independent_capacity_and_paid_work_survives_restart_and_disable`,
  and `shield_dome_collection_validation_rejects_inventory_and_queue_overcapacity`
  retain the authoritative requirements, costs, orders, restart and capacity rules.
- The generic manufacturing browser journey and isolated manufacturing form
  cases retain shared submission and disabled-state wiring.

Explicitly lost: the single combined Large Shield Dome browser check of artwork
loading, its technology dialog and exact cost presentation, and its particular
submission/refresh UI wiring. Deterministic rules do not claim to replace these
visual/browser assertions. No production behavior changed. Prior shared-bootstrap
call-site audits remain applicable; this failure provides no new established
shared defect to patch. This PR owns retirement and validation, with no speculative
shared repair deferred.

Local validation at `693d5392` plus this retirement: 65 options/manufacturing-order
unit tests passed in 451ms. The retained manufacturing journey and defense
comparison browser cases passed (5.078s bundle preparation, 3.9s runner).
`git diff --check` passed; no server or production code changed. Existing runners
cleaned up browser processes and temporary preview bundles. The first queue
attempt is failed validation and will be superseded by a new PR-head run before
re-enrollment; do not count the earlier green PR run as validating this revision.

### PR #431: retire unexplained mobile report archive/restore hang

Queue run `43509794193`, attempt 1, merge revision
`272bfde56b9c65bd88144f69aa47f760af1ed855`, job `132176934887` (features 5/6)
completed 109 of 110 cases. Matching the collected case inventory to the completed
log entries identifies the sole unfinished case as `delete and restore reports
persist across list, detail and reload at 390px` in `report-deletion.spec.ts`.
This is not inferred from the final completed test: that was an unrelated resource
cooldown case. Browser execution began 21:22:04 UTC, the last other case completed
21:26:17, and task-scoped cancellation completed 21:37:58. Preparation was 9.8s;
setup before the browser step took about 67s. Cancellation skipped diagnostic
artifact upload; the final job log is retained in the Actions run.

The outstanding browser operation cannot be recovered from that log. API live
logs returned BlobNotFound, and the browser log viewer required a separate sign-in.
No evidence establishes a GitHub/runner outage or a product regression. The run
remains incomplete, not passed. History (introduced in #62, response-gated in #378)
and this ledger contain no prior repair specific to this case. Inspection of its
fixture and navigation/receipt sequence did not explain the hang. A single local
run with `DEBUG=pw:api` passed unchanged: 5.860s preparation, 7.1s case execution,
8.0s runner total. That establishes intermittency, not a repair.

Under the unexplained-failure rule, retire only the 390px duplicate; preserve the
same 1440px journey with every assertion. No timeouts, retries or production
behavior change. Lost browser coverage is the combined mobile list → repeated
archive/restore → direct detail reload → list persistence tour. Existing mobile
`archive and restore respond at the target edge without opening the row`,
`E archives selected reports and the open detail`, and `detail archive returns
only after acceptance with list context` cases retain independent touch/control
and route wiring. Deterministic `report-state.test.ts`, `report-reads.test.ts`,
and `report-cleanup.test.ts` retain visibility projection, accepted/rejected and
stale receipts, preserved read state, and restoration rules. No common fixture
defect was established, so the shared response helper and independent negative
and race scenarios are unchanged. Do not recreate this journey under another name.


## November 13, 2026: Terraformer database stack-overflow recurrence

PR #433 head `d1b96416c3555982e870017794c00ddcc55073fc`, CI run
`43549382517`, rules job `132308106208`, aborted
`terraformer::terraformer_activation_restart_and_power_loss_preserve_capacity_in_both_runtimes`
with SIGABRT/stack overflow after 1.174s. No assertion failed; 38 earlier rules
cases passed and one subsequent case was unrun. This is a test-harness recurrence,
not a provider outage.

The first repair is `e1c70cdf` (PR #356), documented in
[Briefing verification](../verification/briefing-ui.md): both runtime cases were
boxed while preserving assertions. Under the one-repair policy the scenario and
its private helper are now removed. No rename, replacement mega-journey,
additional boxing, stack increase or unchanged retry is used.

[Jump Gate verification](../verification/jump-gates.md#pr-ci-recurrence-and-disposition)
records the exact retained/lost coverage and timings. Existing deterministic
Terraformer tests preserve its mechanics and committed-work permutations; shared
PostgreSQL rules/construction tests preserve activation, persistence and both
runtimes. The removed unique coverage is the all-prerequisites real-database
Terraformer journey and its final projection assertion. Other dual-runtime rules
fixtures passed the failed CI run; no independent follow-up is left unowned.


## November 14, 2026 — built homepage diagnostic capture and smooth scroll

`homepage-built.spec.ts`, first local repair of diagnostic captures after enabling
landing-page motion. No prior smooth-scroll repair found in its three commits or
this ledger. The API trace stopped at `locator.screenshot` scrolling the tall
universe section, after all content/focus checks passed. Native smooth scrolling
prevented capture positioning from settling; one capture timed out at Playwright's
screenshot limit, and the remaining run plus a diagnostic trace were interrupted.
This is a screenshot preparation defect, separate from the production global
`animation: none !important` defect caught and fixed by the new motion assertions.

Correction: each optional diagnostic screenshot supplies a screenshot-scoped
`html { scroll-behavior: auto !important; }` stylesheet. It is restored by the
screenshot API; actual anchor interaction and normal/reduced-motion checks remain
unmodified. No sleeps, retries or deadline increases. CMO revision-3 record owns
rerun results and captures. If this repair fails, remove this optional screenshot
path and preserve functional/motion assertions; do not add another workaround.

Disposition: the one screenshot-scoped-style repair also failed at the same
`locator.screenshot` positioning step. Removed all seven optional diagnostic
capture calls from the built-homepage suite, without renaming/replacing test
scenarios. Functional, image-readiness, overflow, navigation, hydration and
normal/reduced-motion assertions remain. Final visual evidence is captured in
the visible CUA browser, independently of the functional runner. The interrupted
API trace is retained in the private CMO review3-scroll-diagnostic.log; failed
capture evidence is linked in the CMO revision-3 review record. No second repair,
retries, sleeps or timeout increases.

Final classification/update: without diagnostic capture, no-JS image positioning
also failed. The broader cause was global smooth-scroll CSS, not only screenshot
preparation. Removed that global scroll rule and confined smooth movement to the
universe link's user activation (native immediate fallback without JavaScript).
All 10 functional cases then passed in 7.2s. Owner subsequently required hover-only
arrow movement; updated that requirement and two affected cases passed in 4.7s.
Optional diagnostic capture code remains removed; CUA provides current visual QA.


## November 14, 2026: Homepage motion scoping preserves game overrides

PR #435 head `fe035bbe`, CI run `43628101245` attempt 1, exposed a product
regression in the landing-page exception to the global immediate-state rule.
`:root:not(:has([data-public-landing])) *` increased selector specificity and
beat existing class-level `!important` animation/transition opt-outs. The
component quick-build and tutorial-disclosure checks, empire wealth motion,
command HUD motion and briefing icon cases correctly detected disabled motion.
Review thread `4575162195` independently identified the same mechanism.

The production fix wraps the root condition in `:where(...)`, preserving the
old reset specificity for elements and pseudo-elements while excluding the
landing page. Existing game overrides and reduced-motion rules regain their
precedence. No test was removed, changed, retried unchanged or given a longer
wait; this is not a flaky-test repair. Focused component/application motion and
built-homepage verification run before pushing, with exact results retained in
the PR verification record. Original failed CI evidence remains available.


## November 14, 2026: Homepage CTA test callers updated

The reviewed rename from “Join the current universe” / “Join the open beta” to
“Play free” left old accessible-name selectors in local/hosted account-entry
tests. Run `43628101245` retained 110/111 completed feature-shard-1 cases and
109/111 shard-4 cases before supersession; the missing cases were the public
history journey and two hosted registration journeys. Run `43629245990` showed
the same outstanding jobs. Inspection establishes stale CTA locators, not a
service outage or timing race. No earlier repair for this rename exists in the
file history/ledger (the old label originated in #278/#300).

Updated those callers and audited `home.spec.ts` and explicit `signup.spec.ts`.
Scope the hero CTA to the Get started navigation and the final CTA to its named
section, since both now say Play free. Preserve every URL, history, enrollment,
registration-policy and auth assertion. This is selector maintenance for an
intentional UI requirement change; no retries, timeout changes or deletion.
The explicit full-system signup suite receives only the selector change and is
not claimed as executed by fixture-browser validation.


Run `43630486499`, head `5d247daa`, additionally caught two obsolete design
contracts in `bootstrap-ui.spec.ts`: “homepage centers policies and highlights
news, GitHub, and Discord” required centered desktop policies and a purple
Discord button; “open beta notice appears before public enrollment with approved
policy links” required the removed hero beta panel. Their original additions
were #53 and #145; no prior repair for this requirement change was found.
Update these existing cases to the owner's reviewed layout: centered mobile
policies/right desktop policies, four aligned community rows, and one small
homepage beta note above the footer. Auth-page beta notice and policy-link
assertions remain. Names now describe the changed requirement; this does not
reset repair history. Validate all bootstrap/home/hosted-auth cases together.

## November 16, 2026: Empire header composition invalidated briefing geometry lookup

PR #444, head `ead86dee`, CI run `43937162429` attempt 1, job
`133544802711`, failed both viewport variants of “Empire briefing icon opens by
keyboard or touch and remembers acknowledged progress” in `tutorial.spec.ts`.
The test assumed the heading's immediate parent was the header and that its
next sibling was the resource ledger. The new name/emblem grouping made that
sibling null, producing a deterministic getBoundingClientRect TypeError before
any briefing interaction assertion. The old exact 8px gap also described the
superseded small-title layout, not the requested larger heading and touch target.

Classified as a stale test contract. Checked the test's Git history and this
ledger: earlier changes covered motion/viewport product fixes and screenshot
preparation, with no prior repair of this lookup. First repair: measure the
semantically located heading, resource totals, and briefing link directly;
assert a compact nonnegative gap of at most 16px and independent nonoverlapping
briefing placement. Preserve all keyboard/touch, attention, acknowledgment,
reduced-motion, and viewport-overflow assertions. Repository search found no
other header.nextElementSibling or spacing.extraHeight callers.

`npm run test:ui -- tutorial.spec.ts -g 'Empire briefing icon' --workers=1`:
2 passed (preparation 5.392s, execution 9.4s), on `ead86dee` plus this repair.
No sleeps, retries, timeout changes, deleted scenarios, or production edits.

## 2026-11-17: release repair PR #453 exposed delayed rename autofocus

Run `44144806219`, head `595840998d856bbdb8bf379436e0efa0c09fc58b`,
failed `overview name popover saves and restores focus at 1440px` in
`empire-identity.spec.ts`: the profile input existed but remained inactive.
The retained screenshot shows the loaded popover without input focus. History
and this ledger were checked; the overview scenario was introduced in PR #444.

This is a product focus defect, not a fixture repair or infrastructure retry.
A controlled component response reproduces it at both 1440px and 390px: show
LoadingRegion, then deliver the profile while its minimum-duration overlay is
still inert. React's one-time autoFocus cannot focus the newly mounted input;
removing inert later does not retry it. Both new cases failed against the old
product at the same focus assertion, then passed after the product fix.

LoadingRegion now accepts an optional initial focus target and focuses it once
when loading and its overlay finish. EmpireName shares that target with its
popover, so Base UI's opening focus and async form readiness agree. Background
refreshes do not reclaim initial focus. The existing application journey retains
all assertions; no timeout, sleep, retry or test deletion was introduced.
The sibling scan found SettingsIdentity explicitly disables autofocus, while
PlanetRename mounts synchronously outside a loading region. No sibling repair
was needed. Desktop/mobile screenshots and focused journey results are retained
in the originating release chat and its durable release directory.

## 2026-11-17: PR #453 queue exposed an obsolete upgrade-blocking scenario

Merge-group run `44149648676`, integration `baf32ca719cbcae6e109d29c9198cb87bdfe7095`,
failed `production edits wait for an in-memory upgrade command`. The second
SetProduction correctly used the current settings revision 1 and crystal 100,
while the test expected a later synthetic revision 2 / crystal 80.

History shows PR #445 (`816b01c1`) changed this from a restored legacy-upgrade
scenario into an in-memory scenario and removed its reload/intent removal. Those
states have different admission contracts: `pendingCommand` fences an active
body command with no known intent, but permits independent production edits when
an upgrade's quote/intent is retained. The original fixture lost that evidence on
reload; the replacement retains it. Its 300ms autosave debounce sometimes fires
before the test's unrelated synthetic update and sometimes afterward. The test
was asserting obsolete blocking behavior; this is not a gameplay regression or
an infrastructure failure, and an unchanged retry would not repair it.

Remove only the obsolete upgrade variant. Keep every assertion of the existing
in-memory SetProduction waiting/rebase browser case. The deterministic
`game-projection.test.ts` case now asserts that a known upgrade allows production,
missing intent fences it, and rejection releases that fence. Existing
`production-autosave.test.ts` retains queued edits/revision merging, same-body
unknown-intent blocking, other-body independence and rejected-edit recovery.
This retires invalid browser coverage rather than renaming/recreating it or
weakening a valid user guarantee. No production source, waits or timeouts change.
The earlier rename focus defect remains a separate product repair.

The sibling production variant also claimed a committed command was visible at
viewer revision 1, the same revision as the old snapshot. Its fixture now advances
viewer revisions with settings commits and reports that actual minimum revision,
so a receipt cannot reconcile against the pre-commit snapshot. The fixture's
optional revision callback is used only by this scenario; other callers retain
their existing behavior. This is part of the same fixture audit/repair, not a
changed runtime ordering guarantee. The focused retained browser case passes.

### Hangar reward-link popup fixture

PR #457's first queue run (44223130409, integration commit `30c313af`)
failed the locked-dye keyboard navigation case. The popup navigated to the
correct Rewards URL, but the component gallery served its own entry point and
threw “Unknown component scenario” before the test closed the tab. The first
fixture repair serves a document at the exact destination path and waits for
its heading. The test still verifies source focus, native new-tab navigation
and the body-scoped URL including its fragment. The other component popup
journey, for the account link, already supplies its destination this way.

## November 18, 2026 — Linux database test stack exhaustion

PR #483 head `c9a5b400a64dd64fc3140b99cc68334cd7ae9386`, run
`44394859906`, aborted two PostgreSQL tests on the default Linux test thread.
Job `135122051963` aborted the Nanite activation, restart and acceleration
scenario in 0.612 seconds. Job `135122052097` aborted the invited attack
group, late join, defense, battle and returns scenario in 4.351 seconds.
Both reported SIGABRT from stack overflow. The other rules tests that ran
before the Nanite case passed.

First repair for these two cases: split each long async journey into
heap-pinned phases. Each phase releases its local snapshots and query futures
before the next starts. Keep the real commands, both runtime modes, restart
and every original assertion. Compiler layout diagnostics measured the Nanite
test future at 63,480 bytes before the change. A reduced-stack diagnostic
localized the original Nanite overflow to its outer poll frame. A 1 MiB stress
probe can still exhaust the stack deeper in bootstrap/deserialization, so it
is unsuitable as a test gate. The normal runners keep their existing thread
stack settings. Other tests using the same command helper exercise independent
gameplay and did not exhibit these two failures in the recorded run.

With the repository runner on the Mac validation machine, focused execution
after the repair passed in 14.014 seconds for Nanite and 14.131 seconds for
the invited group. GitHub checks exercise the default Linux stack.

Both repaired cases passed on Linux at `e065ccf23d188907b0a0736b76db4953293c5117`
in run `44397065241`. Its remaining PostgreSQL job `135129839678` subsequently
failed in the player lookup plan test. PostgreSQL reported six bind parameters
for the seven-parameter production fleet query. This was its only test-side
call using the extracted SQL. Bind the optional parent ID and exercise both the
ordinary lookup and parent lookup with the existing buffer bound. All 18
migration tests passed locally in 10.472 seconds.

## November 25, 2026 — worker timing validation

On `9f7a46f0` with the worker observability changes, adding an observed
`GameService::step` to
`planet_names_survive_restart_publish_to_other_players_and_retry_once` exhausted
the native test stack (SIGABRT at 2.049 s). The original fixture on the same
application code passed in 3.222 s. Moving the extra resolution into a boxed
helper still overflowed at 2.536 s. Removed the added timing scenario and
retained the original planet-name regression. No timeout or stack-size change.

The focused inventory transaction test in `jump_gates` covers serial/scoped
commit phases, affected rows, rollback and replay. Separately, a disposable
API/worker run admitted and applied four fleet dispatches across both sources
and modes, with an independently held advisory lock. PostgreSQL confirmed a
waiting backend before release at admission and again at worker commit. Both
endpoints exported the separate wait and hold phases, and the admission-cohort
report recovered all four pairs and their phase durations.

### November 23, 2026 — single-read bootstrap fixture

PR #500 run 45307445108 at `300b6620` failed the epoch-restart and
incompatible-data assertions in `crates/application/tests/bootstrap.rs`.
Both injected faults on a second world read that bootstrap no longer makes.
The fixture now returns EpochChanged from the bound read on the selected
attempts, retaining restart and three-attempt exhaustion coverage. Each
protocol must use exactly one world read and return matching view/settings
speed and profile. A foreign binding must fail before any world read.

### November 25, 2026 — fleet Review and launch feedback

Local validation used `71e766e94dec452fdbbc95b1cdfa75ae74155485` plus the dispatch
performance changes. The first 85-case Dispatch component run finished with
84 passing cases. Its coordinate-validation case expected zero quote requests
after the player had restored a valid destination. Preparing terms for that
valid draft is now intended. The replacement checks that no review opened
and no launch occurred. The invalid-coordinate cases still require zero
reads. Auditing the other quote-count assertions found cases depending on
prefetch timing. They now check the reviewed ship manifest, destination
identity, or the exact held request, as appropriate.

Separate application coverage holds the overview at a newer revision while
the player receives a confirmed launch. It checks the visible HUD, inline
feedback and the observation POST for the actual command. Browser Back
revalidates the saved review. A normal warm Review checks the original quote
count and reuse observation. A mounted recovery case retains the next draft
while the player reopens a rejected order. Existing uncertainty coverage
retains its original command ID and single submission.

Independent reviews identified a stale quote after an A–B–A edit/refusal
and missing gesture timing for Galaxy quick launches. Controlled controller
tests now exercise those paths. The mobile Harvest application test then
recorded acceptance and receipt delivery while its confirmation visibility
observation was missing. The Harvest sheet covered the initial paint and
its close did not change viewport intersection. The client now checks again
when the native dialog closes and releases fleet submission after applying
the receipt. The unchanged case passed in 3.4 seconds, with 4.2 seconds of
bundle preparation and 4.1 seconds of suite execution. This was a product
failure. The test and its existing repair history were retained.

The full component run took 1.4 minutes, including the failed case, after
6.8 seconds of bundle preparation. Affected component cases and application
journeys were run again as each fix landed. The independent moon target case
now reviews a named second moon with its own ID. Captures cover the Dispatch
flow and quick launches in the running application at 1440 × 900 and 390 × 844.

The final focused moon review passed. Playwright reported generated line 1064.
Its cached source map contains the exact reviewed file at source line 956,
blob `d1e84f973aa94a98d25c6d5974cc8bf685520031`. The one-case run finished
in 1.6 seconds. All four independent review packets were read-only. The last
packet's SHA-256 was
`e1b61d7f520dfaa1f5bd1c567200e5ee08ca21602a2742d17cf2ae98da8e6544`.

### November 25, 2026 — idle Messages recovery

On `0656fc2d`, PR 506 CI run `45626381108` attempt 1 passed 735 of
736 component cases. The Messages screen test still expected its third
history request at five seconds. The recipient-driven implementation correctly
kept the count at two. Its original migration in #490 used that interval
to check that a passive refresh preserved the thread and composer.

The updated case keeps the original initial refusal, explicit retry, held
incremental read, focus and draft assertions. It checks that idle history and inbox reads stay quiet until the two-minute fallback, drives a recipient invalidation through the coordinator, and
exercises the two-minute fallback after a later message has no wake. PostgreSQL
coverage checks that a send wakes exactly its participants and read receipts
only wake their owner. Other fake-clock advances in the component suite do not
assert this Messages polling contract. The two focused Messages cases passed
with 3.117 s bundle preparation and 1.0 s execution. Independent review of
patch `7064fb8e62657c9429489114a3264359fba04689ba56906598a7c6aad324eb01`
passed both cases after tightening the idle boundary and checking both request
counts. All eight PostgreSQL social cases passed in 19.684 s.

## November 28, 2026: exhausted observed-planet simulator journey

Season sync PR522, head6b2da9c6, CI46167749284 attempt1, journey
job141049037556 failed the final `withFixtureResponseStatus` at line391:
expected422, received200. The saved failure DOM already shows “All fleet slots
are occupied” in Dispatch and no confirmation. `usePreparedFleetQuote` can issue
a background FleetQuote for the previous three-ship intent; the test's matcher
selects only type/speed and can mistake that200 for the edited two-ship review.
This is a test ordering defect, not evidence of an accepted invalid launch.
The other120 journeys passed. No unchanged retry was run.

This exact sequence already used its repair in the November2 creation-only moon
entry above. Retired `combat-simulation.spec.ts` and its journey contract under
the one-repair rule, without renaming/recreating it. Its case identity remains
`5733571b35c1f6571f07-e7de8e2284af4666f891` in the historical migration inventory;
this entry supersedes that inventory's retained disposition.

Retained deterministic protection: `dispatch-requests.test.ts` checks occupied
slots, stale/cancelled preparations, draft changes and fresh review;
`dispatch-review-session.test.ts` checks binding review/commit;
`dispatch-reads.test.ts` checks advisory read ordering. Mounted
`observed-simulator.component.spec.ts` retains the actual report reader/modal,
observed/unknown intelligence and editable simulation;
`fleet-drafts.component.spec.ts` retains edited historical draft submission.
The lost browser-specific coverage is the combined report → simulator → routed
Dispatch handoff and its cross-screen focus/width checks. It is an explicit gap,
not claimed replaced by unit tests. Shared response helpers remain unchanged;
callers must match request identity/full intent when background reads overlap.

The same follow-up fixes a real profile error: failed persistence before a new
POST is now “not sent”, while prior uncertain commands remain uncertain. The
new mounted storage-refusal case failed against the old product with the exact
misleading message before the product repair; this is a regression demonstration,
not a defective-test repair. No request is sent, the draft stays editable, a
sanitized report is accessible, and saving works after storage is restored.

Validation on b4322233 plus this follow-up:69 focused deterministic cases pass;
two mounted profile cases pass (4.870s preparation,2.6s browser), then the affected
storage case passed after shared Textarea styling (1.9s browser). Desktop1440 and
mobile390 captures inspected after the final styling. Lint, formatting, component
typecheck, news generation and both independent browser-inventory policy checks
pass. Fresh browser_test_reviewer read the patch, original failure artifact and
prior repair, and found no blockers. Runners cleaned up their own servers and
ports. No unchanged simulator rerun, timeout increase or second repair was used.

### November 28, 2026 — quote refusals during Dispatch preparation

PR #520 run 46149519023 attempt 1 at `50f07d9d` passed 735 of 736
component cases. “Attack protection is checked at review and launch races
have readable receipts” expected a beginner-protection alert. The failure
snapshot showed a valid Attack review. The fixture had allowed preparation
after selecting Attack, then switched its quote response to a refusal without
changing the draft or revision. Review could reuse the earlier successful quote.

This is the first recorded repair for this case. Configure the refusal before
selecting Attack, and keep the later successful review and launch rejection.
The same ordering issue existed in both viewport cases for “dispatch cargo
capacity follows current estimates and edits”. Set the capacity refusal before
entering the over-capacity amount. The other Dispatch refusal fixtures set the
failure before changing inputs, hold preparation across a revision change, or
quote flexible cargo on Review.

The three focused mounted cases passed with 4.482 s of bundle preparation and
7.8 s of execution. Independent review passed all three after adding specific
capacity-error, corrected-review and retained Attack-selection assertions.

### Alliance inbox · Contacts menu keyboard focus

The phone-width Messages component case at 65442508 opened Contacts a second time, sent End and Enter to the page, and selected Friends while expecting Blocks. Its failure trace ended with the Friends roster visible. The repair waits for the menu's initial Friends focus after reopening and for End to move focus to Blocks before activation. The assertion still exercises keyboard navigation. An audit of the other Contacts menu openings found no other immediate End/Enter sequence.

The initial extension of the mail-inbox journey looked for the remaining count in the desktop navigation badge. The trace showed its accessible name is “Unread inbox items” at every positive count. The command HUD exposes the number, so the assertion now checks its accessible name after the matching read receipt. Existing report navigation and focus checks still run.

## November 28, 2026 — phone HUD displayed-read journey

Retired `mark shown read from orb leaves unloaded and archived reports unread at 390px`. The inbox change adds a second real “Mark shown as read” button to the document. The HUD case used a document-wide button locator and failed before submission with two matches. This case had already used its timestamp-ordering repair, recorded in [the original verification](../verification/report-mark-shown-read.md). The Reports journey still checks the submitted IDs, unread badge and untouched archived and unloaded reports. Mounted HUD tests cover its controls, focus and pagination. The phone HUD button-to-request-to-badge sequence loses its application-level check.

## November 30, 2026 — mobile inbox selection and folders

Retired `type filters share the mounted list and the contacts menu is keyboard accessible at phone width`. Its previous focus repair is recorded under “Alliance inbox · Contacts menu keyboard focus.” In the redesigned view, the case sent Enter before the closing search sheet restored focus. The trace ended on the search trigger with the folder menu closed. The report triage component still verifies keyboard folder selection and focus through loading, filter return focus, and bulk selection. The mail inbox journey retains search and folder context. The combined phone keyboard tour through Contacts and conversation history is no longer in the gate.

## November 30, 2026 — newspaper art evidence

Retired the unpublished `only_the_signed_owners_opted_in_report_livery_survives_a_repaint` end-to-end database scenario. Its bootstrap rejected uppercase fixture account names. After correcting those names, its cleanup attempted to delete a report still referenced by its recipient row (SQLSTATE 23503). Neither failure exercised publication rendering. Sender/side selection and raster colors now have deterministic unit coverage. The existing report-submission database test covers consent rejection. The ship artifact privacy and deletion test verifies the original rendition, sender role and count on the opted-in submission. Clipping authorization and citation scope have a separate direct database check.

### HUD caption history across remounts

CI run 47472754762, job 145525090921, reached the first probe-loss caption
and failed before the remount. The trace and page snapshot show “Whoops.”
still rendered after the test jumped its browser clock. This case takes its
first repair. It pauses the browser clock, remounts with the caption visible
and checks that the remount clears it before virtual time advances. A second confirmed loss still checks that the remounted
HUD retains the commander's humor cooldown. The caption engine unit test
checks the last visible millisecond and exact expiry using its controlled clock.

## December 13, 2026 — S001 salvage rehearsal

First repair for `opening_salvage::relief_harvest_return_probe_and_hunt_are_playable_once_per_source`.
Run `49158010126`, attempt 1, PostgreSQL world job `151220271073` at
`540a592e` aborted with SIGABRT on the Linux test thread after 2.248 s.
Fourteen cases had passed, including the three new recruitment scenarios.
No assertion failed. Seven later cases were cancelled.

The shared flight helper gained another nested future in this change. The
long Sunday test kept setup, arrival, combat, inventory and survey work in a
single debug poll frame. Pin its phases separately and pin the nested launch,
submission and drain futures at the shared helper boundary. Keep the scheduler,
payment, retry and recipient checks and the default runner stack. The focused
PostgreSQL run covers all five users of the Sunday harness.

The initial local recruitment fixture omitted the planet selector for inventory
grants (run `f6fae047`). Its one repair specifies all planets on the two
single-planet test empires. Run `e77d6292` then exposed a product issue with
the operator's flight deadline serialized as a string. Reading the deadline as
a bigint corrected that response without changing the test. Both paid missions
passed locally in `c5fc60ee` and on Linux in the job above.

## December 16, 2026 — retention fixture statistics

At 9d5448d0, CI 49907467546 attempt 1, job 153811341128, the resumed
maintenance pass in `interrupted_batches_converge_under_new_load_and_keep_claims`
returned `Unavailable` at retention.rs:429. The driver cause was unavailable.
The unchanged case passed locally. A disposable PostgreSQL 16.10 rehearsal
of the 2,048-row backlog exposed a planner dependency on automatic statistics.
The command query estimated one eligible row and rejected 1,048,064 join pairs.
The event query repeated a bitmap scan for the 512 candidates. With explicit
statistics the same rollback-only queries took 6.2 and 1.5 ms, down from 76.6
and 66.6 ms on this machine. These are local samples, not CI timings.

First fixture repair for this failure. Analyze the two loaded tables once per
initial backlog in all three cases sharing the loader. Keep the 16-row arrivals,
the real interrupted connection, all 19 passes, protected rows, batch counts,
and production lock and statement limits unchanged.
