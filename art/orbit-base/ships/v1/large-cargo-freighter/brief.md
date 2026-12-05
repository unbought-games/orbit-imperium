# Orbit Base Large Cargo

The 25,000-resource freighter carries five of the same standard container. One sits behind the bow, followed by two pairs. Narrow rails and two engines behind the last row preserve the selected silhouette. Ethan selected the [shape study](shape-study.png) on December 4, 2026. The [finish study](finish.png) was generated with the built-in ImageGen tool using that study as the edit target. The brief called for deep ocean teal enamel on the ship, marigold enamel on the freight, gunmetal hardware, preserved geometry and a transparent background. The model revision was unavailable. The finish and emblem placements are ready for owner visual review.

## Player paint and markings

Primary colors the hull and painted engine housings. Accent colors the freight boxes, including their doors, lid ribs and painted sides. Window glass, nozzles, vents, locks, catches and exposed metal keep their original materials. The artists’ reference swatches are `#146b76` and `#df9223`. New Hangar designs use Orbit Base’s usual available Steel and Gold dyes.

The near mark sits between the latches on the forward container’s visible side. Paired placement adds a mark on the near container in the middle row. The slots use the renderer’s existing near and paired identifiers. The package supports full and layers-only empire insignias. [Paired Starwing in layers-only treatment](emblem-proof.webp) · [Independent dyes and 96 px silhouettes](palette-proof.webp)

## Rebuilding the package

The [cargo preparation script](prepare.mjs) calibrates the registered 1536 × 1024 sRGB finish using [editable region boundaries](regions.svg) and separates the original paint pigments from neutral hardware. It cleans the exterior matte, preserves antialiased edges and writes the calibrated master and the two-channel drawing. Slot coordinates are in [master pixels](emblem-slots.json). The offline workbench reads the [v1 material maps](orbit-base-large-cargo/v1/manifest.json) beside the source art. All source and package artwork is free under CC BY-SA 4.0, attributed to Orbit Imperium contributors / Unbought Games, LLC.

```sh
node art/orbit-base/ships/v1/large-cargo-freighter/prepare.mjs
npm run art:orbit-base -- large-cargo
node tools/ship-livery/large-cargo/verify.mjs
npm run test:ship-appearance
```

The original shape study SHA-256 is `7f2b9aad99734e848dc6588bf6ff0fa0530fe4c15f7d53c3c9a5375a01b5ca4f`. The original color edit SHA-256 is `e7a9695151fe814c008f89f57e22f14731c7cfefeae8f6391ed08bf2bea07641`. The manifest records hashes for all compiler inputs and shipped maps. The workbench loads this package directly from the authoring directory.

The [forward-bay study](forward-bay/README.md) adds a registered empty deck and a removable cable reel to the local fixed-view workbench. It documents the source edits, material ownership and reproducible offline preview.

The [five-bay workbench](cargo-bays/README.md) extends the same process to all five mounts, including the newly exposed aft container faces and a modular greenhouse.
