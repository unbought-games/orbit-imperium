# Report sharing

Choose **Share report** on a combat, contact-lost, or espionage report. The game copies the public URL and shows it for manual copying. Anyone with the link can read the publishing player's observation. New links include observed names and coordinates. Existing links retain their original disclosure settings.

Sharing, reading, starring, archiving, and restoring a report are independent. A link has no time limit. Under **Settings → Shared reports**, the player can find links from both the inbox and archive and explicitly unshare one. Unsharing invalidates that URL. Sharing again creates a new one. Copies already saved by readers or chat services may persist.

## Management API

`POST /v1/universes/{universe}/reports/{report}/share` accepts a binding context and a tagged action, `Create`, `Status`, or `Revoke`. Management requires the recipient's authenticated binding and the applicable request protections. Creating an active share returns the existing token. Older clients can still supply their disclosure options on creation. Each recipient independently controls their own link.

The authenticated reports query accepts `filter.shared_only: true`. Use `include_hidden: true` to list active shares across folders. The server applies recipient and universe scope and the filter before pagination.

## Public reader

`/reports/shared/{token}` serves the observation in the initial HTML. The interactive reader starts from the same public projection. Open Graph and Twitter cards point to an on-demand PNG at `/reports/shared/{token}/preview.png`. The document, preview and public JSON endpoint (`/v1/shared-reports/{token}`) respect the publishing recipient's visibility and stored disclosure settings. A lost-contact report contains only the attacker's observations. Unobserved espionage sections stay unknown.

Names are recorded at publication. The recursive projection excludes private fleet identifiers and return timings and preserves exact quantities. Invalid or revoked links are unavailable. An active link retains its source observation and survives an epoch change when the universe data is retained. The upgrade preserves previously active URLs and leaves already unavailable URLs retired. Public responses discourage caching.

Commemorative publication on an empire profile is a separate action. See [Empire profiles and lasting history](../features/empire-profiles.md).
