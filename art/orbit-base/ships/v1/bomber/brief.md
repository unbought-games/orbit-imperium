# Orbit Base Bomber · Bombardier Beetle

Ethan selected [shape study 10](shape-studies/10-bombardier-beetle.png) on November 28, 2026. The rounded back, three overlapping bomb hoods and tucked-in amber bridge give this heavy siege ship its beetle profile. The finish and emblem positions are candidates for Ethan’s visual review.

The Bomber opens defended worlds for the fleet behind it. The 7,500 hull, 1,000 attack and 500 shield come from its standard rule profile. The repeated visible bombs interpret its rapid fire against launchers, light and heavy lasers, and ion cannons. The blue engine depicts Impulse Drive. Completed Hyperspace Drive 8 switches propulsion profiles, raising effective speed from 8,800 at Impulse 6 to 17,000 at Hyperspace 8. This package has one fixed view of the baseline drive. [Rules](../../../../../rules/content/bomber.json) · [Engine verification](../../../../../crates/engine/tests/bomber.rs)

## Paint and emblems

Primary coats the dorsal shell, brow, jaw and lower hull armor. Accent covers the three articulated hoods, including the bevels facing the bombs. The racks, bomb bodies and fins, bridge glass and impulse grille retain the original materials. The fixed-view renderer reads the frozen material and response maps for every dye change. Pale, near-black, saturated and matching-color proofs use the same pixels.

The near placement uses the forward hood. Paired adds a smaller mark on the aft hood, where the raised plates give a second visible surface. Each mark follows its panel’s perspective and clips to accent paint. A plate seam separates the near mark from the next section. Full insignia and layers-only treatments use the shared game compositor.

[Green/Gold with paired Wayfinder layers](beetle-green-gold.webp) · [Graphite/Red with a full Starwing on the near hood](graphite-red.webp) · [Independent-channel and 96 px proofs](palette-proof.webp)

## Source and rebuild

The selected built-in ImageGen study is the original 1536 × 1024 input. Its SHA-256 is `efdbd7cf23ee66f45857711ae844907e9a643e500678b6a780e5deb82e650ae5`. The [shape brief](shape-studies/brief.md) preserves the generation prompt. The [preparation script](prepare-master.mjs) isolates the original on transparent alpha and transfers its photographed light and texture onto slate and champagne. Preparation uses the same [registered material drawing](livery.svg) as the package. Its contours were traced on the photograph and adjusted to local image edges. SVG red marks primary, green marks accent, and blue locks hardware. The [slot quads](emblem-slots.json) use master coordinates.

From the repository root, install the locked npm dependencies and run:

```sh
node art/orbit-base/ships/v1/bomber/prepare-master.mjs
npm run art:orbit-base -- bomber
npm run art:orbit-base:proof -- bomber
npm run test:ship-appearance
```

The [local builder manifest](../../../../../apps/web/public/art/ship-skins/orbit-base-bomber/v1/manifest.json) binds the Bomber class, reference swatches, renderer, color space, input hashes and five runtime maps. The skin ID is `orbit-base-bomber`, revision `v1`. The reference reconstructs the prepared master exactly. A second preparation and compilation reproduced all package bytes, including the preview. Source and runtime art are free repository artwork, attributed to Orbit Imperium contributors / Unbought Games, LLC under CC BY-SA 4.0.

The explicit local acceptance journey saves Green/Ivory through the Bomber editor, samples both paint channels and a bomb against the saved image, and reopens equipped art at desktop and mobile widths. The local package is ready for final visual review.

## Local verification, November 28, 2026

The final game and art revision was `b517412f`, based on `0f296c21` with the Dreadnought installed. All 19 ship appearance tests passed in 5.07 seconds. The explicit Make journey passed against a clean checkout with six distinct equipped artwork IDs and zero page errors. Service preparation took 14.031 seconds and the browser journey took 61.130 seconds. The disposable database, network and volume were cleaned up. The independent browser-test review passed.

The Green/Ivory recipe differed from both initial dyes. The native saved art matched the live canvas at the dorsal shell, forward hood and forward bomb. The saved state and responsive image were inspected in the Hangar and Shipyard at 1440 × 1000 and 390 × 844. The [thumbnail comparison](thumbnail-comparison.png) shows the selected Beetle beside the Shipyard Bomber, Battlecruiser and Dreadnought. Ethan accepted the shape. Final paint and emblem approval remains open.
