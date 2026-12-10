# Player API permission catalog

Orbit's application crate classifies gameplay operations for the external `/v1` API. Every permission has a stable ID, such as `reports.detail` or `fleet.espionage`, and a read or write effect. Orbit checks the decoded operation against the authenticated credential and the selected universe’s live policy before dispatch. The existing binding, visibility, alliance role, admission and bot participation checks still apply. [Application catalog](../../crates/application/src/player_permissions/mod.rs) · [OpenAPI contract](../../contracts/openapi.json)

## Reading the contract

Every OpenAPI operation has an `x-player-access` extension. The root `x-player-permission-catalog` contains permission effects, named groups for typed requests, and method/path dispositions for mounted routes outside the documented API.

- `requires` lists all permissions for an operation. A report downloader uses `empire.binding`, `reports.list`, and `reports.detail`. Marking the downloaded reports as read is a separate write.
- `cases` selects a group by the decoded operation. For example, follow the gameplay command through World, LaunchFleet, and its mission to find `fleet.espionage`. The interactive and machine command envelopes use the same classifier for the validated gameplay command.
- `each` applies a classifier to every item in a validated bulk request. The full request requires the union of those permissions.
- `projection` identifies a player operation that needs an empire-scoped response or resource lookup before delegation. `public_or_player` distinguishes public output from an authorized player's view. `public_or_account` identifies a public view with account-only enrichment.
- `account_requires` combines account authority with the listed gameplay permissions. Saving a design and equipping it in the same request requires the equip permission.
- `public`, `first_party`, `account`, `service`, and `telemetry` describe surfaces outside delegated gameplay. `unsupported` denotes a request combination unavailable for the operation.

A player credential acts for one player in one universe. The universe policy and a delegated credential’s grant must both permit every required operation. HTTP and MCP use the same programmatic policy. A read can consume a machine observation allowance. A phalanx scan is a write because ordering it takes a gameplay action. The same player's existing reports are reads.

## Enforcement

The verifier assigns browser cookies and native player tokens to the player policy. Verified bot tokens use the programmatic policy and retain their existing participation limits. Player API keys carry a read-only grant and authenticate as one empire. The V1 adapter passes the decoded operation to the same application policy evaluator. No client-supplied mode, transport name or HTTP method determines the credential’s authority.

A denied gameplay operation returns HTTP 403 before admission. The updates stream checks the policy at subscription and again before each batch. The initial game snapshot checks the permissions for the data it includes. Account, service and first-party routes use their own authorization. Account-owned ship artwork requires a first-party session. Universe-less catalog and media requests check each active membership of a player session, or the single membership of a programmatic credential. The alliance-specific catalog uses the stored alliance universe. [Operator settings](../operations/universe-configuration.md#player-and-programmatic-access)

## Hosted gameplay MCP

Orbit accepts an empire API key on Streamable HTTP at `/mcp` when the server enables it. At each request, the key verifier resolves the current empire membership, grant and universe policy. Tool discovery uses those permissions. Tool calls dispatch to the same V1 router in the same process, where the decoded operation and resource visibility are checked again. For a tool covering multiple query variants, discovery requires at least one permitted variant and execution checks the chosen one.

FastMCP generates tool schemas from the published V1 contract. The stdio adapter uses these directly. For hosted MCP, the generator exports the same schemas and their V1 routes into the Orbit binary. The Rust MCP SDK handles HTTP negotiation and JSON-RPC. [Connection and operator settings](../operations/player-api-keys.md#connect-to-hosted-mcp)

## Maintaining the catalog

Add a method/path disposition to the route table and classify any new typed variants in the exhaustive Rust matches. Run `npm run contracts:permissions` from the repository root to regenerate the OpenAPI extensions. Run `npm run contracts` to regenerate the TypeScript types and hosted MCP catalog. A supported new empire-key read gets a tool automatically. When two routes share a permission, assign a distinct tool name with `x-mcp-name`. For a key-readable operation that needs a different mapping, supply the implementation or record its reason in the operation’s `x-mcp-exclude` field. The contract check rejects missing mappings and stale generated tools. Run `make test-player-permissions` to check the classifications against mounted routes and the published contract. [Route table](../../crates/application/src/player_permissions/routes.rs) · [Typed classifiers](../../crates/application/src/player_permissions/operations.rs)

The tables below use paths relative to `/v1/universes/{universe}/` unless a path starts with a slash. Lists of permission IDs correspond to the operations in the same order.

## Observation and planning

All entries in this table are reads. The full overview includes fleets, production, queues, and a report-unread indicator. Granting it permits that whole player projection. A report collector needs only binding discovery, report listing and report detail.

| Entry point | Operation | Permission |
| --- | --- | --- |
| GET `binding` | Discover this player's current binding | `empire.binding` |
| POST `overview` | Current empire snapshot | `empire.overview` |
| POST `settings`, POST `catalog` | Universe settings, active gameplay catalog | `universe.settings`, `universe.catalog` |
| POST `quotes` | Upgrade, Demolition, Research, Manufacture, Transport | `construction.upgrade_quote`, `construction.demolition_quote`, `research.quote`, `manufacturing.quote`, `fleet.quote` |
| POST `progression-options` and `progression-options/bulk` | Inspect Upgrade, Demolition, Research, Manufacture. Check every request in a bulk call. | `construction.upgrade_options`, `construction.demolition_options`, `research.options`, `manufacturing.options` |
| POST `world` | Galaxy, ResolveDestination | `galaxy.system`, `galaxy.resolve` |
| POST `world` | MissionSites, ResolveMissionSite, Tutorial | `sites.list`, `sites.resolve`, `tutorial.view` |
| POST `world` | FleetQuote, FleetEstimate, JumpQuote, DepotSupplyQuote, MissileQuote, AbandonmentQuote | `fleet.quote`, `fleet.estimate`, `fleet.jump_quote`, `depot.supply_quote`, `missiles.quote`, `colony.abandon_quote` |
| POST `combat-simulation` | Simulate supplied forces under universe rules | `combat.simulate` |
| POST `rankings` | Player standings | `rankings.view` |
| POST `player-profiles` | SelfAccount, Rankings, Galaxy, Incoming, Report | `profiles.lookup` plus the source permission where applicable (`rankings.view`, `galaxy.system`, `empire.overview`, or `reports.detail`). SelfAccount needs only lookup. |
| POST `reports`, POST `reports/{report}` | Paginate recipient reports, fetch one recipient's detail | `reports.list`, `reports.detail` |
| POST `reports/{report}/share` | Status, including any existing share token | `reports.share_status` |
| GET `commands/{command_id}` | Retrieve an existing player-bound receipt for the specified epoch | `commands.receipt` |
| GET `updates` | Subscribe to invalidations, resets and receipt outcomes | `empire.updates` plus `commands.receipt` for the current unfiltered stream |
| GET `bot-status` | Own identified machine player's status and allowance | `bot.status` |

The catalog covers supported operations for the universe's negotiated gameplay protocol. For example, the accepted legacy transport quote maps to the same permission as a fleet quote. Use the world FleetQuote operation for a modern fleet quote. A generic Fleet payload in the quote types does not establish support in every handler. A permission does not enable a payload the handler or game rejects. [Quote types](../../crates/engine/src/commands.rs) · [World query variants](../../crates/application/src/world.rs) · [Profile sources](../../crates/application/src/player_profiles.rs) · [Update events](../../crates/application/src/updates.rs)

## Gameplay commands

These are writes. POST `commands` and POST `machine/commands` use the decoded command, including the nested World action and fleet mission. Keep the existing envelope, caller-type and protocol restrictions. Paired presence is part of admission of the authorized gameplay command. A denied command cannot create a presence record. A standalone presence call has its own permission.

| Operation | Permission |
| --- | --- |
| StartUpgrade, StartDemolition, CancelConstruction | `construction.upgrade`, `construction.demolish`, `construction.cancel` |
| TrimDevelopmentQueue | `development.trim_queue` |
| StartResearch, CancelResearch | `research.start`, `research.cancel` |
| StartManufacture, by item kind Ship, Defense, Missile | `manufacturing.ship`, `manufacturing.defense`, `manufacturing.missile` |
| SetProduction | `production.configure` |
| LaunchFleet, by mission Transport, Harvest, Espionage, Attack | `fleet.transport`, `fleet.harvest`, `fleet.espionage`, `fleet.attack` |
| LaunchFleet, by mission DestroyMoon, Deploy, Colonize, Hold | `fleet.destroy_moon`, `fleet.deploy`, `fleet.colonize`, `fleet.hold` |
| LaunchTransport where supported | `fleet.transport` |
| RecallMission or legacy RecallFleet | `fleet.recall` |
| JumpShips, SupplyHoldingFleet | `fleet.jump`, `depot.supply` |
| CreateAttackGroup, InviteAttackGroup, RevokeAttackGroupInvitation | `attack_group.create`, `attack_group.invite`, `attack_group.revoke_invitation` |
| ScanPlanet with a sensor phalanx | `phalanx.scan` |
| LaunchMissiles, ScrapMissiles | `missiles.launch`, `missiles.scrap` |
| RenamePlanet (including a moon), AbandonPlanet | `body.rename`, `colony.abandon` |
| EnterVacation, ExitVacation | `vacation.enter`, `vacation.exit` |
| RequestEmpireDeletion, CancelEmpireDeletion | `empire.request_deletion`, `empire.cancel_deletion`. Retain recent-auth requirements for interactive players. A delegated grant alone cannot satisfy them. |
| SetTutorialPresentation, OpenTutorial, ReviewProductionSettings | `tutorial.set_presentation`, `tutorial.open`, `tutorial.review_production` |
| RecordForegroundPresence via POST `presence` | `presence.record` |
| MarkReportRead, MarkReportsRead, or POST `reports/read` | `reports.mark_read` |
| POST `inbox/read` | Each selected target requires its corresponding write permission from `reports.mark_read`, `social.mark_read`, `social.mark_circular_read`, `social.mark_application_read`, or `press.mark_notice_read`. |
| SetReportStarred | `reports.set_starred` |
| SetReportHidden, SetReportsHidden | `reports.set_hidden` |
| ArchiveReport | `reports.set_hidden`. Archiving preserves the public link for both values of the legacy `revoke_share` field. |
| POST `reports/{report}/share`, Create or Revoke | `reports.create_share`, `reports.revoke_share` |
| POST `bot-retire` | `bot.retire`, for the identified machine player under its existing retirement rules |

For a report downloader, `reports.detail` can return an espionage report the player already received. Probing a target requires `fleet.espionage`. A phalanx scan requires `phalanx.scan` even though it returns information. Both initiate gameplay. [Command variants](../../crates/engine/src/commands.rs) · [World actions and fleet missions](../../crates/engine/src/world.rs) · [Bot admission and recovery](../operations/bots.md)

## Alliances, messages and newspaper

The prefix in the last column applies to every suffix on that row. For example, `alliance` + `accept` is `alliance.accept`. Alliance officer powers are evaluated by the ordinary role checks, including after a role change.

| Entry point | Effect | Typed operations | Permission prefix and suffixes |
| --- | --- | --- | --- |
| POST `alliances/query` | Read | Directory, Mine, Detail | `alliance` + `directory`, `mine`, `detail` |
| POST `alliances/commands` | Write | Create, Join, Apply, Withdraw, Accept, Reject, Leave, Kick | `alliance` + `create`, `join`, `apply`, `withdraw`, `accept`, `reject`, `leave`, `kick` |
| Same | Write | Update, SavePresentation, SetRecruitmentProfile, SetInvitation | `alliance` + `update`, `save_presentation`, `set_recruitment`, `set_invitation` |
| Same | Write | SaveRole, DeleteRole, AssignRoles, Transfer, Disband | `alliance` + `save_role`, `delete_role`, `assign_roles`, `transfer`, `disband` |
| Same | Write | CreatePost, EditPost, DeletePost, PinPost | `alliance` + `create_post`, `edit_post`, `delete_post`, `pin_post` |
| POST `alliances/media` | Read | List | `alliance_media.list` |
| Same, then PUT `alliances/{alliance}/media/{media}/content` | Write | Begin and upload the reserved object's bytes | Both require `alliance_media.upload` |
| POST `alliances/media` | Write | Delete | `alliance_media.delete` |
| POST `chat/query` | Read | Rooms (includes the latest visible message), History | `chat.rooms`, `chat.history` |
| POST `chat/commands` | Write | Send, Read | `chat.send`, `chat.mark_read` |
| POST `social/query` | Read | UnreadSummary, Conversations, ArchivedConversations, Messages, Circulars, ArchivedCirculars, Contacts | `social` + `unread_summary`, `conversations`, `archived_conversations`, `messages`, `circulars`, `archived_circulars`, `contacts` |
| Same | Read | PressNotices | `press.inbox`. The summary grants unread counts only, including the optional press count. Circulars can include the recipient's application notices. |
| POST `social/commands` | Write | Send, Read, Hide, Restore | `social` + `send`, `mark_read`, `hide`, `restore`. Read advances the message read state. |
| Same | Write | Circular, ReadCircular, HideCircular, RestoreCircular, ReadApplication | `social` + `send_circular`, `mark_circular_read`, `hide_circular`, `restore_circular`, `mark_application_read` |
| Same | Write | ArchiveInbox, RestoreInbox | Check every target against its report visibility, conversation, circular, or press notice permission for the requested direction. Up to 500 targets fit in each command. |
| Same | Write | ReadPressNotice, HidePressNotice, RestorePressNotice | `press` + `mark_notice_read`, `hide_notice`, `restore_notice` |
| Same | Write | RequestFriend, AcceptFriend, RemoveFriend, Block, Unblock | `social` + `request_friend`, `accept_friend`, `remove_friend`, `block`, `unblock` |
| POST `newspaper/query` | Read | Desk, ArticleFeedback, Inbox, PreviewReport | `press` + `desk`, `feedback`, `inbox`, `preview_report`. PreviewReport also requires `reports.detail`. |
| POST `newspaper/commands` | Write | SetArticleVote, WriteToEditor, SubmitTip, Dispute, PlaceAd, WithdrawAd, Reply, ReadNotice | `press` + `vote`, `write_to_editor`, `submit_tip`, `dispute`, `place_ad`, `withdraw_ad`, `reply`, `mark_notice_read` |

A tip or dispute can attach private report evidence to a submission. Require `press.attach_report` (write) and `reports.detail` when a report is attached. The optional inclusion of appearance evidence requires a separate `press.share_appearance` write. Neither action creates a public report link. SavePresentation covers the current SetIdentity, SetHall, SetTemplateDocument and SelectTemplate edits. [Alliance actions](../../crates/engine/src/alliances.rs) · [Social actions](../../crates/application/src/social.rs) · [Newspaper actions](../../crates/application/src/newspaper/mod.rs)

## Player settings, identity and media

| Entry point | Effect | Operation and permission |
| --- | --- | --- |
| POST `player-preferences` | Read or write | Omitted/null preferences → `preferences.view`. Supplied preferences → `preferences.save`. |
| POST `arrival` | Read | Load → `arrival.view` |
| Same | Write | SetRecruitment, SetAppearance, Complete → `arrival.set_recruitment`, `arrival.set_appearance`, `arrival.complete` |
| GET `/v1/empire-profiles/{player}`, GET `/v1/history/{id}` | Read | Public projection is available under current visibility rules. Owner-enriched profile or event → `profile.view` or `profile.history`, restricted to the credential's bound empire. |
| POST `/v1/empire-profiles/{player}` | Write | Identity, Visibility, Select, Publish → `profile.identity`, `profile.visibility`, `profile.select_event`, `profile.publish_event`. Resolve the path player before applying the universe policy. |
| POST `insignias` | Mixed | Load → `insignia.view` for an empire-scoped projection. Equip → `insignia.equip` (write). Save and Delete require account authority and `insignia.equip` because editing or removing a selected design updates the equipped insignia. |
| POST `ship-appearances` | Mixed | Load → `ship_appearance.view` for an empire-scoped projection. Equip, Reset, Cancel, Retry → writes `ship_appearance.equip`, `ship_appearance.reset`, `ship_appearance.cancel`, `ship_appearance.retry`. Save edits the account library. |
| GET `/v1/media/ship-appearances/{id}/{index}` | Read | `ship_appearance.artwork` once the artifact is verified for the bound player and universe. The current lookup checks account ownership. |
| GET `/v1/media/insignias/{symbol}/{version}` | Read | Bundled public media use ordinary public delivery. For authenticated catalog delivery use `insignia.media` with the existing installation and access checks. |
| GET `/v1/alliance-presentation/catalog` | Read | `alliance_media.catalog`. Resolve an optional alliance within the credential's universe. |
| GET `alliance-media/{media}` | Read | Public display where already published. The authenticated private view requires `alliance_media.view` and current alliance access. |

The cosmetic handlers currently include the account's design library in their responses, including after an equip. Before exposing these operations to player credentials, return an empire-scoped projection or keep the existing route interactive-only. Ship appearance Load can also refresh render requests for equipped designs. A delegated read should use the equipment snapshot directly. A combined Save-and-equip still edits the account library. [Insignia storage](../../crates/storage-postgres/src/insignias.rs) · [Ship appearance storage](../../crates/storage-postgres/src/ship_appearances.rs) · [Profile handlers](../../crates/transport-http/src/empire_history.rs)

## Other v1 surfaces and their disposition

| Surface | Classification for player credentials |
| --- | --- |
| GET `/v1/public/universes/{universe}/players` and `planets`, including OPTIONS | Anonymous published observations and CORS preflight. No player grant. Preserve publication cadence. |
| GET under `/v1/public/universes/{universe}/newspaper/` | Public editions, editions/{edition}, clippings/{clipping}, clippings/{clipping}/corrections, sections/articles, authors, authors/{author}, art/{clipping}. Published copy and artwork use existing public access. |
| GET `/v1/shared-reports/{token}` | Public-by-link projection. The share token controls which published report can be read. |
| GET `recruitment`, `invitations/{token}`, `alliances/{alliance}`, `alliances/{alliance}/image`, `/v1/alliance-presentation/symbols/{id}` | Existing public recruitment, invitation, alliance and raster projections. Preserve existing access and rate limits. |
| GET `/v1/commemorations/{id}`, `/v1/orbit-profiles/{id}`, `/v1/my-profile` | Commemorations are public. Orbit profiles aggregate across empires. Serve their public projection to delegated clients. The owner-enriched aggregate and my-profile require account authority. |
| GET `/v1/rewards`, `/v1/rewards/marks`, POST `/v1/rewards/actions` | Account reads and account writes. Claim, create/apply invitation, activate/gift/convert time, gift-link lifecycle, accept/assign gift, and verify Discord remain in the account session. A universe write grant cannot authorize spending an account reward. |
| GET `/v1/rewards/invitation-preview`, `/v1/invitations/{code}`, `/v1/rewards/alliances/{alliance}/honors` | Public invitation previews and alliance honors under existing rules. Any personalized account effects or fields require the appropriate account session. |
| GET/POST/DELETE `/v1/session`, POST `/v1/session/renew`, GET/POST `/v1/registration`, GET `/v1/bootstrap` | First-party session, registration and startup. Bootstrap can return session metadata, memberships and an initial game snapshot. A delegated client uses binding discovery and separately authorized player reads. |
| `/v1/auth/` config, login, entry, login-journey, callback, identity, enroll, backchannel-logout and native login/exchange/logout/logout-all | Identity, enrollment and session lifecycle. No player gameplay grant. |
| POST `dispatch-observations`, GET/POST `/v1/analytics`, GET `/v1/announcements` | Client telemetry/analytics and the announcement feed are outside gameplay permissions. |
| `/v1/rewards/service/` status, diagnostics, invitation-evidence, alliance-snapshot | Service credentials only. No player or automation preset includes them. |
