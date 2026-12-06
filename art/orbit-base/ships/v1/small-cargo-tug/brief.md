# Orbit Base Small Cargo

The rounded harbor tug carries one standard 5,000-resource container. Its offset wheelhouse, crooked antenna, docking fender and short engine pods distinguish its silhouette. Ethan selected the [shape study](shape-study.png) on December 4, 2026. The [finish study](finish.png) was generated with the built-in ImageGen tool using that study as the edit target. The brief called for deep ocean teal enamel on the ship, marigold enamel on the freight, gunmetal hardware, preserved geometry and a transparent background. The model revision was unavailable. The finish and emblem placements are ready for owner visual review.

## Player paint and markings

Primary colors the hull and painted engine housings. Accent colors the freight container, including its doors, lid ribs and painted sides. Window glass, nozzles, vents, locks, catches and exposed metal keep their original materials. The artists’ reference swatches are `#146b76` and `#df9223`. New Hangar designs use Orbit Base’s usual available Steel and Gold dyes.

The near mark sits on the unobstructed side panel between cargo latches. Paired placement adds a second mark on the lid between the raised ribs. The slots use the renderer’s existing near and paired identifiers. The package supports full and layers-only empire insignias. [Paired Crowned Wayfinder in a full shield](emblem-proof.webp) · [Independent dyes and 96 px silhouettes](palette-proof.webp)

## Rebuilding the package

The [cargo preparation script](../prepare-cargo.mjs) calibrates the registered 1536 × 1024 sRGB finish using [editable region boundaries](regions.svg) and separates the original paint pigments from neutral hardware. It cleans the exterior matte, preserves antialiased edges and writes the calibrated master and the two-channel drawing. Slot coordinates are in [master pixels](emblem-slots.json). The Hangar and server read frozen maps from the [v1 runtime package](../../../../../apps/web/public/art/ship-skins/orbit-base-small-cargo/v1/manifest.json). All source and package artwork is free under CC BY-SA 4.0, attributed to Orbit Imperium contributors / Unbought Games, LLC.

```sh
node art/orbit-base/ships/v1/prepare-cargo.mjs
npm run art:orbit-base -- small-cargo
npm run art:orbit-base:proof -- small-cargo
npm run test:ship-appearance
```

The original shape study SHA-256 is `bd5b35841c4e48a4ea43174555e144e1ea65afee0e6a4fd237ec0bc65c403b34`. The original color edit SHA-256 is `ee933b2022ab5a7980723689618e73d1befb4eff39633c84e88fcb66dc3107c5`. The manifest records hashes for all compiler inputs and shipped maps. Small Cargo uses the existing development Shipyard customization flag and the normal save/equip workflow.
