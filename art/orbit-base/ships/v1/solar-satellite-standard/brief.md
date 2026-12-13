# Orbit Base · Standard Solar Satellite

Ethan selected [Standard](standard.png) on December 13, 2026. The two banks of photovoltaic glass and the compact uncrewed drum carry forward the original Solar Satellite silhouette. This stationary collector has no drive effect. It is a free Orbit Base skin for `SolarSatellite` in the development Hangar. The original atlas remains the fallback.

## Materials

- Primary covers the enamel drum and its removable service hatch. The accent covers the two collars, support arms and both sets of panel rails.
- The photovoltaic glass, steel catches, hatch screws, bearings, corner caps and central blue disc retain their own finishes.
- The single [emblem receiver](emblem-slots.json) follows the hatch between its fasteners. Both placement settings use this one surface. The glass stays clear.

[Preparation](prepare.mjs) checks the original painting's SHA-256, removes faint exterior haze, and uses the [editable drawing](regions.svg) to separate the shell, brass and protected fittings. It calibrates the pigments in linear light, retaining reflections and shading. The resulting [master](master.png) and [material drawing](livery.png) share the original 1536 × 1024 canvas. The [reference swatches](paint.json) reconstruct the calibrated master. Players choose their own named dyes in the Hangar.

## Rebuild and inspect

With locked dependencies installed, run from the repository root.

```sh
node art/orbit-base/ships/v1/solar-satellite-standard/prepare.mjs
npm run art:orbit-base -- solar-satellite
npm run art:orbit-base:proof -- solar-satellite
npm run test:ship-appearance
```

The [v1 manifest](../../../../../apps/web/public/art/ship-skins/orbit-base-solar-satellite/v1/manifest.json) binds the maps and authoring inputs. The proof command produces eight finishes and 96 px thumbnails in `test-results/ship-customization/proofs/orbit-base-solar-satellite/v1/`. The [live check](../../../../../docs/verification/orbit-base-builder.md) exercises Ivory and Red with an empire emblem, saves the design and reopens it on mobile.

## Source

Orbit Imperium contributors / Unbought Games, LLC. Free artwork under CC-BY-SA-4.0. Built-in ImageGen supplied the original transparent sRGB painting. The model version was not provided. Inputs were the [original atlas image](../../../../../apps/web/public/art/atlas/objects/solar-satellite-640.webp) and a materials reference sheet showing the Small Cargo tug, magnetic Recycler, underwing Light Fighter study and Census probe. No further generation is needed for paint or markings.

### Original prompt

Use case: style-transfer. Redesign the first image, Orbit Imperium's old Solar Satellite sprite, as ONE new canonical Orbit Base miniature. The second image of four other ships is for material, rendering and finish reference ONLY. Never include those objects or their background. Produce one beautiful detailed isolated game asset on real transparent alpha, landscape 3:2. Imperial standard-issue utility equipment, a little boring, familiar, mass produced in the thousands. A stationary uncrewed power collector. Standard — Keep the original's incredibly simple, immediately recognizable TWO rectangular blue solar paddles, one each side, connected by short exposed hinged metal yokes to a compact central ivory enamel drum. Each paddle is a shallow rigid rectangle about 1.45 times as long as wide, made of four equal large blue glass tiles (2 by 2) with fine photovoltaic grid and slender straight champagne rails. The panels are much thinner than those of the old sprite. Give the little cylindrical drum two restrained warm brass circumferential bands with a few steel latches, one clean broad blank ivory service panel on top. The circular face pointing down-left is a concentric machined silver and dark steel cap with a small flush icy blue ceramic disc at the center. No light bloom, no lens, no aerials. Gently rounded industrial edges. Let the two quiet blue glass surfaces dominate.
Elevated front three-quarter product view, camera about 38 degrees above. The long span of the solar wings runs diagonally from upper LEFT to lower RIGHT, the central unit faces toward lower LEFT. Orthographic, balanced bilateral construction with identical wings in the same plane, whole silhouette in frame, comfortably clear of all edges, fills 90% of width. Simplicity at 96px. Hand-finished photoreal hard-surface model with generous clean enameled shapes, precise joints, bevels catching light, faint edge wear, sparse tiny machined hardware, soft studio key from upper left, cool bounce, deep contact shadows on the object only, very subtle soft light reflected across the dark sapphire cells. More understated than image 1. No clutter, ornate detailing, external glow, engines, thrusters, cockpit, people, guns, terrain, background, cast floor shadow, text, numbers, logos, insignia, watermark or display board.
