# Orbit Base Colony Ship

This local artwork package for `Ship/ColonyShip` uses one passenger hull, one bow emblem and six interchangeable habitats. The [master](master.png) shows River Valley in the reference finishes. The [compiled package](orbit-base-colony-ship/v1/manifest.json) lives alongside its sources. This revision does not register a skin in the Hangar.

## Paint and habitat

- Primary (`#9899a5`) covers the bow, cabin decks, keel and engine housings. Accent (`#d3ac83`) covers the long side panels, dorsal trim, drive collars, cradle and the outward faces of the retaining bands. The [drawing](regions.svg) and [offline separation](prepare.mjs) exclude the glass, settlements, bridge, illuminated passenger windows, vents, clamps, exposed mechanisms and blue impulse rings. The renderer uses frozen material and response maps from the shared Orbit Base compiler.
- The one `near-wing` receiver is the visible forward side panel. The example uses the public Starwing insignia. The renderer accepts a caller-supplied emblem texture and preserves low-contrast combinations.
- Choose `river-valley`, `sunwell`, `icefall`, `blue-haven`, `nightbloom` or `ember-isles`. The landscape and its glass reflections are one fixed layer. [Window contours](habitats/windows.svg) leave the ribs and anchor hardware in front. [Optics](optics.mjs) projects each alternate through the same curved glass at build time. The [plate index](habitats/v1/layout.json) binds the resulting RGB inserts to the master. Each occupied texel replaces only the RGB inside a window. Every recipe keeps the master's alpha.
- [Example recipe](example-recipe.json) uses Graphite and Gold with Nightbloom. An empty object restores the original River Valley without a marking. Hex inputs are for offline review.

## Rebuild from the repository root

```sh
npm run art:colony-ship:build
npm run art:colony-ship:verify
npm run art:colony-ship:proof
npm run art:colony-ship:render -- art/orbit-base/ships/v1/colony-ship/example-recipe.json /tmp/colony-ship.png
```

The proof command writes full-size painted PNGs, recipes, 96 px comparisons and dye tests to `test-results/colony/`. Verification compares the six decoded RGBA hashes against the original study, checks each paint separately on named parts and verifies that changing scenery preserves the painted ship and marking. Reference colors reconstruct the original masters. Steel and Gold are a separate pair of named game dyes.

## Sources and verification

The 1536 × 1024 retained-band master and five 1254 × 1254 landscape paintings came from built-in ImageGen. The tool did not expose the model revision or seed. The [prompts](habitats/prompts.txt), [master binding](paint.json) and [landscape bindings](habitats/sources.json) record the inputs. All color changes use the deterministic finish-decal-v1 renderer. Free artwork by Orbit Imperium contributors / Unbought Games, LLC, under the repository's CC BY-SA 4.0 artwork terms.

Verified locally on the working diff over `e6e8cef98c54f2e5113c4025b09a966ae9962435` with Node 24.18.0 and Sharp 0.35.5. The repeated build reproduced all 14 material, habitat and package files byte for byte. The manifest SHA-256 is `539f00822ec54f1331d55ea6d7256d4d59040996674e763e6f7ef638b26c3e08`. Reloading the example recipe reproduced the Nightbloom proof exactly. Dependency preparation took 7.24 s, build 1.36 s, verification 1.49 s, proof generation 3.32 s, 29 shared renderer tests 7.93 s and configured lint 5.25 s. No test failures, runner queue, deployment or server processes.
