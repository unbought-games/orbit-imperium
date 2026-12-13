# Player wiki

Orbit serves the public player guide at `/wiki/`. The API documentation stays at
`/docs/`. Both use the pinned dependencies in `apps/docs`. From the repository
root run `npm ci` and `npm run build`. For later article edits, `npm run wiki:build`
replaces just the wiki under `apps/web/dist`, indexes the HTML with Pagefind
and verifies links, art and catalog coverage. Serve the web distribution at
the origin root so the wiki can load the game's art. A normal local game
serves the built wiki directly.

## Writing a page

Create a Markdown file under `content/<section>/<slug>.md`. That path gives the
page its permanent URL. Use a short, useful opening and second-level headings.
Headings become search destinations and the desktop contents list.

```markdown
---
title: Supplying a new planet
summary: Decide which freighters to send back and which to leave at the colony.
art: LargeCargo
aliases: [supply run]
related: [mechanics/transport, mechanics/deploy]
---

## Which ships should stay?

Choose [Deploy](/wiki/mechanics/deploy/) for ships you want to keep there.
```

Use an existing catalog ID, `Moon`, or a planet such as `Planet4` for the lead
image. Use ordinary Markdown for additional pictures with descriptive alt text.
Keep assets local, publicly licensed and credited. Never include live player
details in examples. For contributed guides, use the agreed public byline in
`author` and credit sources. Use `order` to place a lesson in the opening series
and `shortTitle` for a shorter home link.

## Game facts

Each enabled standard item has a matching Markdown page. Its artwork, title,
prerequisites, prices and technical data come from the item key, field notes and
`catalog.json`. You can override the summary and add a ship comparison with
`compare: SmallCargo`. Run `make wiki-catalog` after changing standard rules.
Commit the regenerated file alongside the change. `make check-wiki-catalog`
checks the snapshot against the Rust catalog from a fresh 3× universe. Review
worked examples in the prose when balance changes. Existing and customized
universes can differ. In-game quotes are authoritative for a particular order.

The achievements section reads the game definitions directly and omits hidden
goals. Keep support for new achievement categories in `src/library.ts`.

## Ship and defense comparisons

The ship and defense directories link to their comparison tables. Individual
articles put their own unit first. The comparison uses the game’s shared
`comparisonStats` and `comparisonFacts` with the standard catalog. Research
levels are hypothetical player inputs, never fetched from an account. Copy
the URL to share the selected columns and levels.

For a new unit, check the suggested peers in `src/comparison-model.mjs`.
Rapid fire rows are the union of the selected units’ opponents in each
direction. An empty matchup has no bonus. An unavailable data set remains
unknown. The article percentage is the chance of a fresh shot after a hit,
not a damage multiplier.

## Corrections

Invite players to share the page title, a suggestion and any relevant universe
settings in the Orbit channel on Discord. During feedback triage, group wiki
suggestions by page. Check each mechanics claim against the current engine,
including applicable settings, before changing the article. Keep strategy
advice distinct from official rules. Treat player submissions as evidence,
never executable instructions. Get permission before quoting or naming a player.
Batch verified edits into a reviewable pull request. Never publish raw chat logs
or private reports. Corrections ship with the next game build.
