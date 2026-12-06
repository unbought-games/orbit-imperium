# Five-bay Large Cargo

The offline workbench gives each of the five 5,000-unit mounts a choice of standard freight, cable reel, sealed greenhouse or empty deck. The stock arrangement is the approved 1–2–2 freighter. The forward, mid-far, mid-near, aft-far and aft-near IDs stay fixed across loadouts. The game catalog defines base capacity as 25,000. These authoring controls change the illustration.

## Artwork and composition

The [forward bay](../forward-bay/README.md) supplies the original reel and the registered bow assembly. The additional edits in [sources](sources) supply a continuous empty floor, two views of uncovered aft containers and a glazed botanical cassette. Each source was edited offline using built-in ImageGen. The model revision was unavailable. Source and derived artwork are free under CC BY-SA 4.0, attributed to Orbit Imperium contributors / Unbought Games, LLC.

The [compiler](compile.py) registers the edits against the original bow, outer armor and engine hardware. It retains the native stock render outside the changed mounts, extracts whole containers including their door rods, and fits enamel colors to the approved painting. The front doors of the aft containers and the isolated far container reveal details otherwise hidden by their neighbors. The reel and greenhouse are cut out once and filtered in premultiplied alpha at each seat's position and scale. The [compositor](../../../../../../tools/ship-livery/large-cargo/bays.mjs) draws far to near, then the bow. Copper, plants, fittings and glazing keep their own finishes. Each Starwing marking stays with its original receiving container.

Version 2 URL fragments store one bounded load ID per bay, both colors and emblem visibility. Version 1 links still restore the original forward configuration with the other four bays stocked. Defaults fill missing or unrecognized choices. This standalone HTML works offline. Equipping the new cargo arrangements in the game would require extending the Hangar recipe.

## Reproduce

From the repository root, with the locked npm dependencies installed, use the committed plates or rebuild them from the authoring images.

```sh
uv run --script art/orbit-base/ships/v1/large-cargo-freighter/cargo-bays/compile.py
node tools/ship-livery/large-cargo/verify.mjs
node tools/ship-livery/large-cargo/build.mjs /tmp/large-cargo-five-bays.html
```

The verification checks the approved stock pixels, dye and emblem ownership, exposed rails, independent selections, legacy forward renders and all 1,024 recipe round trips. For visual review, empty an entire row, leave a single aft container, mix all four choices, then repaint and reload at mobile and desktop sizes.

## Generation inputs

- `deck.png` was edited from `../forward-bay/sources/empty.png`.
- `aft-containers.png` used the forward-empty master and the new empty deck.
- `isolated-aft.png` was edited from the two-container aft view.
- `greenhouse.png` was edited from the new empty deck.

**Empty carrier**

> Fixed-view game asset edit. Preserve the attached freighter's precise position, orientation, camera, canvas 1536x1024, structural silhouette, bow at lower left and both aft engines at upper right. Remove ALL FOUR remaining yellow ISO freight containers from the ship, leaving an EMPTY working carrier hull. Do not replace them with any cargo. Reveal the five empty hardpoints: the existing front single central mount, then two abreast in the middle row, two abreast in the aft row. Make the mid and aft floor level consistent with the bow deck but preserve all armored crossmembers, structural rail down the center between the paired bays, aft bulkhead and mounts. Teal outboard rails follow the precise same lines as reference. Show graphite steel floor panels, inset metallic tracks, discrete locking lugs, fasteners and contact shadows. No yellow plates, no glowing stripes. Match the lighting and texture of the existing forward deck. Keep the exact bow, side armor and engine housings absolutely fixed. High fidelity edit, one image, no words, no diagram. Transparent surroundings.

**Two aft containers**

> Localized edit to this exact four-container teal spaceship freight carrier, same framing and pixel coordinates. Remove the TWO yellow containers in the MIDDLE ROW, the ones nearest the already empty forward deck. Leave exactly TWO existing standard yellow containers side by side at the very stern immediately in front of the silver twin engine pods. Lock their tops, proportions and location exactly. Complete the lower parts of the fronts, door latches and side walls of those two aft boxes now visible. Expose the recessed graphite steel floor and tie-down rail pairs of both newly empty middle bays, preserve armor/side rails/cross beams, original empty bow bay, both engines, framing and lighting. No new hardware or loads. One 1536x1024 transparent image. Reference two supplies the unoccupied deck geometry, reference one supplies the existing stern boxes.

**Isolated far aft container**

> Pixel-registered local edit to this exact cargo freighter. Leave the single yellow container on the FAR SIDE, the visually UPPER LEFT container, right where it is along the far outer side rail. Remove only its adjacent yellow container on the NEAR SIDE to its right/lower right. There must now be exactly ONE existing yellow box at the far aft left. Restore the newly visible sliver of the far container's gunmetal latch hardware, ochre side and its base in the mounting rack. The cargo cutaway stays clean, no distortion. Reveal the empty steel rails and floor of the near-side aft position that is now bare. No movement of camera, hull, far box or engines, absolutely identical 1536 x 1024 view, pose, materials and original lighting. No writing or extra details, outside the hull transparent.

**Botanical cassette**

> Edit this exact image of the EMPTY teal space freighter: install JUST ONE sealed botanical freight cassette, in the FORWARD central bay immediately behind the lower-left bow. Leave ALL FOUR bays in the upper right entirely EMPTY, retain every steel cross bar, floor, and engine. ONE compact, purpose-built pressure greenhouse the footprint of one standard long container. A low long transparent segmented glass barrel vault parallel to the long axis of the ship, satin ivory narrow pressure ribs, several distinguishable lush bright ferns and citrus saplings rooted in trays with a few amber fruits, front airlock hatch and visible dark steel base frame. Sharp glass reflection and clean shadows, light from upper left, tiny silver hardware. Keep it well inside outer hull on every side, with metal deck around its base. Height comparable to freight container, slightly lower. Premium mechanical product photography, match ship's camera and world scale. Keep the exact 1536x1024 canvas, hull pose, crop, geometry, machinery and deck, no words or decorative graphics. Transparent background.
