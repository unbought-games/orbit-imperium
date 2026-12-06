# Development and self-hosting

[Back to Orbit Imperium](../README.md) · [Documentation index](README.md)

The backend is written in Rust with PostgreSQL for persistent game state. A React and TypeScript frontend is served by the same application process. Run the commands below from the repository root.

## Requirements

- Rust 1.99.0, with rustfmt and Clippy (configured in `rust-toolchain.toml`)
- Node.js 24.18.0 and npm 11.16.0
- Make
- Python 3.11 or newer with venv and pip for MCP contract generation and checks
- Docker with Docker Compose
- PostgreSQL 16.10 (provided by Docker Compose)

## Running locally

```sh
make dev
```

This prepares dependencies, starts PostgreSQL in a Compose project isolated to this checkout, builds the server, creates a rich playground if missing, and starts the backend and hot-reloading frontend. The command prints the actual URL. Sign in with **user/password**. Ports and the frontend proxy are configured automatically.

Run `make dev` again to resume retained progress. Use `make dev-reset` to restore the current playground and standard rules. Reset affects only this checkout's development database. An existing running local stack sees the replacement; when stopped, reset starts the stack. `make dev-setup` prepares the world without serving it.

Edit the running world with the built-in CLI:

```sh
./orbit world show
./orbit world set ships 1:50:8 cruiser=100 --user user
./orbit world scenario apply edits.json
```

See [world management](operations/world-management.md) and [scenario recipes](../scenarios/README.md). `dev-seed` is retired; no password files or universe UUIDs are needed for the default playground.

For phone testing, bind to your computer's LAN address, which is also used for the frontend origin:

```sh
ORBIT_DEV_HOST=192.168.50.48 make dev
```

Replace the example address with your computer's address. Open the printed URL on both devices. Local development enables HTTP cookies with `ORBIT_ALLOW_INSECURE_HTTP=1`. Explicit `ORBIT_ORIGIN` selects the frontend origin and port; `ORBIT_DEV_HOST` controls the interface Vite binds to.

For a separately managed database, use the `orbit` binary with `DATABASE_URL`, `orbit setup`, and `orbit serve`. Make's local lifecycle refuses an ambient `DATABASE_URL` so resetting a playground cannot target a production database.

### Player API documentation

Run `npm run docs:dev` to preview the Fumapress site at the printed server’s `/docs/` path. Edit guides as Markdown in `apps/docs/content/*.mdx` and `apps/docs/content/guides/`. The build regenerates the endpoint reference and its downloadable specification from `contracts/openapi.json`. Run `npm run docs:build` to rebuild the static HTML, search index and Markdown files in `apps/web/dist/docs/`. The full game build includes this step.

### Ship customization development preview

Run `VITE_SHIP_CUSTOMIZATION=true make dev` to enable the new Shipyard and
full-screen hangar for the Light Fighter. Production builds ignore this opt-in.
The other ship classes retain their ordinary artwork.

Live previews run locally in the browser. Saving also needs the separate
[ship renderer](../tools/ship-appearance/README.md): prepare it with
`npm run ship-renderer:build`, then run `npm run ship-renderer` in another terminal
with its documented bearer token configuration. Pass `ORBIT_APPEARANCE_RENDER_URL`
(normally `http://127.0.0.1:52941`) and the matching
`ORBIT_APPEARANCE_RENDER_TOKEN` to `make dev`. The API owns PostgreSQL records and
publishes completed images through its configured asset store. Missing renderer
configuration leaves saved choices intact and reports a retryable render failure.

The preview supports two named paint colors and the empire's current emblem.
Saving affects only the current empire. Editing its emblem automatically refreshes
its authored ship images. Generated player ships and render currency are not part
of this preview.

`make test-ship-customization-live` explicitly exercises real persistence, rendering,
reload/restart and desktop/mobile presentation against a caller-provided disposable
Compose project. It requires `COMPOSE_PROJECT_NAME` and `ORBIT_TEST_DB_PORT` and
refuses an ambient `DATABASE_URL`. It is not part of routine CI.


## Deploying and enabling content

Fresh installations use `orbit setup` before `orbit serve`. Setup applies migrations and creates the first universe, and is safe to repeat. Legacy retained installations without database-owned policy still require the separate configuration bridge; setup does not replace that upgrade. See [universe configuration](operations/universe-configuration.md) for exact setup, live policy, two-artifact rollout and rollback commands.

Fresh worlds include the installed binary's standard content. Roll out the updated server/frontend to all instances, then run `orbit rules upgrade` to activate standard content in existing universes; `--dry-run` previews the changes. Existing configurations and player progress survive deployment. The `rules export`, `rules diff`, and `rules apply` commands remain available for custom/individual changes. See [rules updates](operations/rules-updates.md) for conflict handling and the same workflow on the official hosted server.

## Testing

For test placement and the planned migration to a small browser merge gate, read
the [testing strategy](architecture/testing-strategy.md). Agents must use the
[test-design skill](../.agents/skills/test-design/SKILL.md) when working on tests.
The commands and CI description below describe the current implementation.

GitHub Actions runs [CI](../.github/workflows/ci.yml) on pull requests and pushes to `main`. It runs tooling, client and server tests; client changes also run fixture-only browser tests, and backend/shared/unknown changes run database and browser tests. Documentation-only changes skip those two integration classes. Unknown diff bases conservatively run both. Fixture browser tests run on a separate disposable Ubuntu VM in parallel with the native checks and PostgreSQL tests, so browser feedback does not wait for Rust compilation. The existing `Build, lint and unit tests` check passes only when every selected job passes.

Routine CI has **no configured job, step, suite or per-test execution deadlines**. Node uses its unlimited default, Vitest explicitly sets test/hook timeouts to zero, Nextest only reports slow tests, and fixture Playwright tests use zero test/global timeouts. The continuous release-image workflow also has no custom job deadline. GitHub-hosted jobs still have the platform's six-hour maximum; removing YAML limits cannot remove that cap.

Use controlled clocks and deterministic fixtures, investigate slow setup, and retain every assertion. Functional network timeouts and checks that verify timeout behavior remain in place. Native runners report durations and failures normally; no automatic failure retries are enabled.

| Routine class | Local command | Configuration |
|---|---|---|
| Tooling | `make test-tooling` | Make's Node test command |
| Client | `npm test` | `apps/web/vite.config.ts` |
| Server without PostgreSQL | `make test-server` | `.config/nextest.toml` |
| PostgreSQL integration | `make test-db` | `.config/nextest.toml` |
| Application journeys | `make test-journeys` or `npm run test:journeys` | `playwright.config.ts` and [journey contracts](../apps/web/tests/journey-contracts.json) |
| Application compatibility command | `npm run test:ui` | Same application boundary |
| Isolated interactive components | `npm run test:components` | `playwright.components.config.ts` |
| Component and fixture types | `npm run test:component-types` | `apps/web/tests/components/tsconfig.json` |

Install the pinned Node/npm/Rust tools and npm dependencies. Rust tests additionally need **cargo-nextest 0.9.114** (`cargo install cargo-nextest --version 0.9.114 --locked`, or the [official prebuilt binary](https://nexte.st/docs/installation/pre-built-binaries/)). CI installs that pinned prebuilt version. `make test-tooling` uses Node’s built-in test runner for all tooling tests; no separate environment or test dependencies are needed. No custom test scheduler or timing framework is used.

`make check` runs the three unit classes, static/contract/boundary checks and one frontend build. It does not compile a release binary or start a database. Nextest prepares test binaries before execution; Make runs database suites two at a time, each against its own disposable database, with tests inside each suite serial. Database commands require PostgreSQL already running. CI sets up its own Compose project and removes it in an `always()` step. Install Chromium with `npx playwright install chromium` before browser validation.

`make test-world-local` explicitly exercises two isolated checkout roots, login, live CLI/JSON edits, retained restart, reset, and cleanup. It creates and removes its own disposable Compose projects.

Full-system and container validation remain **explicit-only**. Generous guards allow cold builds and full journeys: Rust and container-image preparation each get 15 minutes, web preparation 5 minutes, individual suites 10 minutes (recovery 15 minutes), combined acceptance 30 minutes, container behavior tests 10 minutes, and database startup/cleanup 3 minutes each. The manual workflow's outer job guard is two hours. The [deadline helper](../scripts/test-timeout.mjs) and [named durations](../scripts/test-budgets.json) apply only to explicit validation, preparation and cleanup. Image building completes under its own preparation guard before the container smoke/isolation deadline begins.

After [disposable database setup](runbooks/ci-runners.md#disposable-test-resources), use `make test-explicit SUITE=signup` for signup alone, or choose `core`, `mvp`, `progression`, `missions`, `raiding`, `recovery`, `migrations`, `rules-updates`, `acceptance`, `container`, or `all`. `all` runs acceptance then container validation. The [explicit workflow](../.github/workflows/explicit-tests.yml) requires an exact `expected_sha` and has no push/PR/schedule trigger. Report real failures and cleanup results; do not omit coverage or claim success from a partial run.


## Deployment

Trusted `main` revisions publish one API/worker image to private ECR after CI
passes. The [image release contract](operations/image-releases.md) describes
OIDC setup, license and dependency notice inspection, and the commit/digest record.

Hosting requires PostgreSQL, a `DATABASE_URL`, and an `ORBIT_ORIGIN` matching the browser URL. Use HTTPS for public hosting, or explicitly opt into unencrypted HTTP as documented above. See the [production setup guide](operations/signup.md) for build commands and configuration, and the [operator runbook](runbooks/development-server.md) for deployment and database maintenance.


Provision PostgreSQL before starting the application. See [deployment requirements](architecture/deployment.md) for process lifetime, persistence, and migration behavior.

### Clients during deployments

Orbit clients use the origin-relative `/v1` API. The universe's game protocol
selects its rules and payload shapes. Discover it once through bootstrap or
`GET /v1/universes/{universe}/binding?request_id={uuid}`. Adding fields to a
response is compatible under `/v1`. Clients ignore unfamiliar fields at every
depth, including in stream events and command receipts. Continue validating
required fields, types, binding identity and command IDs. The server validates
incoming requests against the existing contract.

Each frontend build includes a unique identity in its JavaScript and
`client-build.json`. Ship that metadata with the rest of the immutable asset
bundle. The server advertises the installed identity in
`X-Orbit-Client-Build` response headers. The web client processes successful
HTTP responses and stream events across a build change. Custom or older bundles without the metadata
continue to work without automatic version detection. Vite's development proxy
removes the header because HMR owns the development client.

A different build triggers a brief update notice and reloads the current URL.
The tab records the attempt in session storage first, allowing at most one
automatic reload per ten minutes, including during rolling deployments. If
storage is unavailable or a recent refresh did not resolve the mismatch, the
notice offers a manual reload. Network outages continue to reconnect without
reloading; incompatible data without a new build is reported separately.
Existing tabs from before this recovery feature need one manual refresh to
receive it. Pending orders retain their saved identities and are reconciled
without automatically resubmitting them.
