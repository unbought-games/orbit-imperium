# Orbit Base Destroyer · split bow

Free Ship / Destroyer, Orbit Standard collection, `orbit-base-destroyer/v1`. The split-bow master is a working candidate for Ethan’s visual review.

## Design

The two thick jaws carry the primary batteries inside the bow armor. They keep the broad front of the first study and pick up the twin housings in the original Shipyard illustration. The low citadel, gun galleries and tiny amber bridge windows give the hull scale. Beside the Battlecruiser’s long point and swept shoulders or the Battleship study’s stepped turret line, the two dark battery openings identify the Destroyer at 96 pixels.

The [rules](../../../../../rules/content/destroyer.json) and [field notes](../../../../../apps/web/src/features/progression/catalog-content.ts) describe a heavily armored answer to Battlecruisers and defenses. The 11,000 hull and 2,000 attack informed the jaw armor and recessed batteries. The smaller deck guns suggest repeated engagements with Light Lasers. The 2× and 10× rapid-fire factors describe game behavior. Neither specifies a physical weapon count. The green drive bands follow the family convention for native hyperspace propulsion, base speed 5,000.

## Source and finish

[Master](master.png), straight-alpha sRGB, 1536 × 1024, SHA-256 `9843513d8eafab4af8b2a1dce4631c84872cd3a1d96dfe8bafd9b5f35ca8dd3d`. Built-in OpenAI ImageGen, exact model revision unavailable. The [original prompt](generation-prompt.txt) used the preserved [visual reference sheet](generation-reference.jpg). Upper row at study revision `46709a86`: Destroyer master and study mask, Battleship master, then the Shipyard Destroyer from the public atlas. Lower row at `19e643ee`: installed Light Fighter, Heavy Fighter, Cruiser and Battlecruiser masters. Each reference was fitted to 295 × 215 on charcoal in that order. Artwork falls under the repository’s CC BY-SA 4.0 artwork scope, attributed to Orbit Imperium contributors / Unbought Games, LLC.

[Livery drawing](livery.svg) follows the armor, ochre cheek plates and upper shoulders. Blue holdouts cover the battery interiors, drive rings, main window strips, grilles and optical hardware. The master’s surface wear and lighting carry through paint changes. [Calibration](paint.json) binds the two dyes to the exact source. [Emblem slots](emblem-slots.json) define near and far shoulder planes on the accent receiver. The single view supports no emblem, full insignia or painted layers, with near-only or paired placement.

## Rebuild

From the checkout root, use the repository’s Node version and locked dependencies.

```sh
npm ci
npm run art:orbit-base -- destroyer
npm run art:orbit-base:proof -- destroyer
npm run test:ship-appearance
```

The [runtime manifest](../../../../../apps/web/public/art/ship-skins/orbit-base-destroyer/v1/manifest.json) records all input and map hashes, Sharp version, material encoding and renderer. The registry binds the package to the development Shipyard. Native palette renders are written under `test-results/ship-customization/proofs/orbit-base-destroyer/v1/`. See the [thumbnail comparison](comparison.webp) and [eight palette proofs](customization-palettes.webp).

Owner visual acceptance is pending for the split bow, plating and shoulder placement. This package is local to the Destroyer authoring branch.

## Verification on 2026-11-28

The two-channel reference render reconstructed the source bytes. A second compilation reproduced all seven package files exactly. The manifest SHA-256 is `1715177cf38156a10f046d857560dc403be0eded40df9f9234c9e065ef99c012`. A native saturated crop exposed a strip of original paint beneath the near cheek. Extending the drawing to the lower seam corrected it. Inspected the repaired crop, alpha on white and charcoal, the eight-palette sheet and both thumbnail scales.

The [paired Wayfinder proof](paired-wayfinder.webp) uses Blue and Ivory with navy layers. The [native shoulder crops](emblem-placement.jpg) show the paired layers above and a near-only full hexagon below. Both use the game renderer and free forge-wayfinder and forge-crown originals. The far mark is intentionally smaller. At 96 px the hull is recognizable, while the individual emblem details are too small to read.

The final code revision `27d1c90af5374d381f6af0ee477e2abbe345b421` passed all 19 focused renderer tests in 4.73 s, including the Destroyer’s fixed battery, bridge and drive pixels and independent shoulder placement. Independent browser review caught an initial default-dye check and missing Destroyer-specific emblem assertions. The corrected browser case selects Blue and Ivory, checks both controls after reload, and preserves the existing canvas-versus-artifact sample comparison. A fresh review passed.

The explicit five-hull run used a disposable local database and the production renderer with Node 24.18.0. Build and worker preparation ran via `make test-ship-customization-live`. After the test-only fixes, the same built artifacts ran with the updated live script. Preparation took 14.470 s, the browser flow 58.674 s. Five independent equipped artifacts, zero page errors. The Destroyer artwork ID was `de01e22c-f418-4e4e-968b-38c3af9bcfb0`. The final run directory is `test-results/ship-customization/live/orbit_ship_41208c30d0c94e0781fe51574ca07fa3/`. Its four Destroyer images cover the Hangar and saved Shipyard at 1440 × 1000 and 390 × 844. The final package showed the split bow and paired emblems in both viewports. Database, volume, network and task-owned services were cleaned up.
