# Large Cargo forward bay

The stock freighter uses the approved five-container master in the 1–2–2 layout. The forward mount can carry the original 5,000-unit standard box, reveal its deck or carry a cable-laying reel. The four other containers and both aft engines stay on the ship. Load changes in this authoring study are cosmetic. The game rules give Large Cargo 25,000 base capacity.

## Offline art

Built-in ImageGen produced the two images in `sources/`. The provider did not expose a model revision. The first edit uses the approved `../master.png`. The second uses the first edit as its reference. Both generated canvases include changes outside the bay. Only the registered forward-bay crops enter the preview. Source and derived art are free under CC BY-SA 4.0, attributed to Orbit Imperium contributors / Unbought Games, LLC.

| Source | SHA-256 |
| --- | --- |
| `../master.png` | `084ecf4c2932d5e627aa9af8c164bcf9d1584541560f8504c6bf64ee45cb2b5d` |
| `sources/empty.png` | `fb9dbaf3c3731321103989bfe856a60bb14de8ddf06f516c44418236beaa9823` |
| `sources/cable-reel.png` | `cc7a94b93f98419cf836c209b88bf76cd0ef47a6f9abbdb4a23de09131dbeabc` |

**Empty deck prompt**

> Precision product-art edit, single transparent 1536x1024 view. Starting from the attached approved Orbit freighter in its exact pose, remove ONLY the lone forward yellow container closest to the pointed bow at lower left. The remaining FOUR yellow containers form a two by two array; preserve them. Reveal the empty industrial deck previously under this one box: two recessed dark steel longitudinal freight ways, four compact twistlock sockets, worn anti-slip metal decking and restrained warm brass latch detail, with occlusion shadow at feet but no shadow from the removed freight. Floor sits much lower than box top. Preserve the far side rail and the forward face of the middle-row box behind this empty bay. Keep the surrounding turquoise bow, clamps, side armor, glass, four other boxes, and two engines identical to reference in position, projection, scale, material and lighting. Exact same transparent canvas, no new silhouette, no camera movement, no labels, no border, no extra prop. The empty forward bay must be immediately readable as usable mounting space, physically grounded and in the ship's painted miniature hard-surface style.

**Cable reel prompt**

> Offline game-art edit. Preserve this exact 1536x1024 framing, scale, projection and camera. On ONLY the empty foreground cargo deck behind the nose, install a commercial deep-space cable-laying cassette: one huge broad reel wound tight with burnished reddish copper braided umbilical cable. The axle runs ACROSS the ship's width, so its right end flange is plainly visible from this camera. Distinct forged gunmetal spoke flanges pierced with large triangular apertures, a thick hub and a brake disc. A restrained ivory-painted compact U-shaped steel cradle bolts its four feet into the deck ways, includes two amber latches and a feed guide. At miniature scale the copper coils and dark wheel should instantly distinguish this load from a box. Module is about the height and length of one standard freight container at most and its entire silhouette stays in the forward bay, not covering middle row front faces above the latches. Retain exposed steel floor around all four feet, contact shadows, real material detail and same sharp studio lighting and illustrated industrial realism as the original. Keep the FOUR yellow containers in the two rows behind the module and every hull plate, engine, clamp, bow and bridge exactly registered. No captions, writing, branding, illustrated frame or platform. Outside ship transparent. One image, no change of pose; local insert only.

## Assembly and controls

The compiler aligns each edit to shared landmarks on the stock hull, measures the finish against unchanged panels, and cuts a 650 × 296 px plate and material mask. [Layout](layout.json) defines the mount in master pixels, the reel silhouette and the exposed container faces. Primary dye follows painted rails and hull. Accent dye follows the freight enamel, including the door behind the reel. Copper windings, cradle, latches and deck steel keep their own finishes.

The workbench uses the game renderer for the stock livery and projected Starwing mark. On alternate loads it composites the locally recolored plate over the forward receiver and leaves the second mark on the middle-row container. The original forward-bay preview used version 1 of its recipe, including load, both dye colors and emblem visibility. Reopening that URL restores the image offline. The stock rendering uses the shared ship appearance format. Saving or equipping bay selections in the Hangar would require a game integration.

The current [five-bay workbench](../cargo-bays/README.md) reads those original links and stores new selections in version 2.

## Rebuild

Run from the repository root with the locked npm dependencies installed. Compiled plates are included. Run the first command to reproduce them from the preserved source edits.

```sh
uv run --script art/orbit-base/ships/v1/large-cargo-freighter/forward-bay/compile.py
node tools/ship-livery/large-cargo/verify.mjs
node tools/ship-livery/large-cargo/build.mjs /tmp/large-cargo.html
```

Open the resulting HTML locally. It embeds the art and works without a server. The verifier compares all stock RGBA bytes to the master, checks both dyes and receiver ownership, and bounds every changed pixel to the authored plate. The stock skin's [brief](../brief.md) covers original generation, hashes and its runtime package.
