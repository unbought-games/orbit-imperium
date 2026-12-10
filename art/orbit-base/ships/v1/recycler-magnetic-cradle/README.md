# Recycler · magnetic cradle

Orbit Base, ship ID `Recycler`, local artwork revision `v1`. The stock view is the empty magnetic cradle. In the [finish proof](finish-proof.webp) the three loaded examples carry a Small Cargo box and keel, a Light Fighter wing and pod, and a Heavy Fighter tandem cockpit. The [96-pixel comparison](roster-proof.webp) uses stock paint for all four views.

The 20,000-unit Recycler matches a fragment’s drift and rotation, brings it alongside a row of magnetic docking shoes, and secures it for the flight home. The open bow and belly let the pilot approach irregular wreckage from either direction. The pale steel plates are the magnetic contact faces. The side holds receive smaller pieces through the aft transfer hatch. The torn yellow box follows the cargo fleet’s standard freight module. These choices describe the artwork. Harvest uses the universe’s existing capacity rules.

## Artwork and controls

The [master](master.png) is the accepted 1774 × 887 sRGB painting with its original alpha. Its SHA-256 is pinned in [paint.json](paint.json). The empty master contains all three docking faces, the mating hardware, and the surfaces behind the removable fragments. It is the backing for every load.

* Hull dye covers the blue hull enamel. Accent dye covers the orange access panels and shoe surrounds. The [material exclusions](protected.svg) preserve glass, light sources, bare steel and rubber. The compiler fits the paint response to the master’s chroma so the red-orange panels accept different dyes even where the source blue channel is clipped.
* The [emblem receiver](emblem-slots.json) follows the broad outer plate of the near arm. The common renderer accepts the resolved empire texture on that surface. The example recipe uses the game’s Starwing. The debris always keeps its donor finish.
* Each fragment has a registered position, angle, scale and foreground boundary in the [mount layout](wrecks/layout.json). Offline preparation produces a color plate and a contact map for each load. Red coverage restores the foreground edge and green coverage shades the adjoining hull beneath the wreck. The compositor uses the same fully painted hull for every recipe.
* In the development Shipyard, choose Recycler, open Customize, then select Open cradle, Small Cargo wreck, Light Fighter wreck or Heavy Fighter wreck in Ship skin. Save and equip pins that load’s skin ID and revision along with the dyes and emblem settings. The loader and renderer use the same installed package for preview and saved artwork. The existing development Hangar flag controls access.

## Rebuild and render

From the repository root with the locked npm dependencies installed, run the following.

```sh
npm run art:recycler:build
npm run art:recycler:verify
npm run art:recycler:render -- art/orbit-base/ships/v1/recycler-magnetic-cradle/example-recipe.json /tmp/recycler.png
```

The version 1 [example recipe](example-recipe.json) stores the stable load ID, two hex dyes and emblem visibility. Load IDs are `empty`, `small-cargo`, `light-fighter` and `heavy-fighter`. An empty JSON object restores stock. The CLI renders a local PNG. The [compositor](../../../../../tools/ship-livery/recycler/compose.mjs) takes a texture from its caller for other empire markings.

Verification compares the complete RGBA output with hashes of the four approved study frames. It exercises individual paint channels on named hull and machinery surfaces, checks the extent and ownership of the emblem, confirms the wreck keeps its colors and alpha, and restores a saved recipe after switching loads. The loader checks the hull package and each registered plate against their recorded hashes.

## Sources and rights

Built-in ImageGen produced the fixed-view paintings. The model revision was unavailable. The [generation prompts](wrecks/sources/prompts.md) record the initial saddle concept, the open magnetic revision, and the three damaged donor sections. The source designs are the [Small Cargo tug](../small-cargo-tug/master.png), [Light Fighter](../light-fighter-cannon-pods/master.png) and [tandem Heavy Fighter](../heavy-fighter-tandem/master.png). The compiled [plate index](wrecks/v1/plates.json) records the individual donor-fragment hashes. New silhouettes or views require new source paintings. Changing paint, emblem or load uses deterministic local rendering.

Artwork and accompanying prompts are free Orbit Base content, CC BY-SA 4.0 under the repository artwork scope. Attribution is Orbit Imperium contributors / Unbought Games, LLC.
