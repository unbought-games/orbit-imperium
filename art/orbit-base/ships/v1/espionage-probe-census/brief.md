# Orbit Base · Census

Ethan selected [Census](shape-study.png), study 09, for the Espionage Probe on December 13, 2026. Four trailing aerials and the latched service band identify a standardized Imperial survey instrument. The [finish](finish.png) preserves the camera-free sphere and its inventory plate. The current rules charge 1,000 crystal for a probe with no cargo capacity. Its construction is an art interpretation.

## Paint and insignia

The [master](master.png) uses steel blue enamel on both hemispheres and gold on the service band. These calibration colors are independent of the development Hangar's standard Steel and Gold starting dyes. The inventory plate, latches, porcelain insulators and aerials retain their own materials. [Preparation](prepare.mjs) clears the faint background matte and separates the two enamels offline. The compiler fits the paint response and checks the master hash. The runtime needs only the [v1 package](../../../../../apps/web/public/art/ship-skins/orbit-base-espionage-probe/v1/manifest.json).

The first [emblem placement](emblem-slots.json) sits on the upper shell clear of the inventory plate. Paired placement adds a second mark below the service band. Both use the shared projected decal renderer. New designs use the existing development customization flag. Equipping a design changes that empire's artwork, leaving the original atlas as the fallback.

## Rebuild and review

Run from the repository root with locked npm dependencies installed.

```sh
node art/orbit-base/ships/v1/espionage-probe-census/prepare.mjs
npm run art:orbit-base -- espionage-probe
npm run art:orbit-base:proof -- espionage-probe
npm run test:ship-appearance
```

The proof command writes eight palettes at native and roster sizes. For the real save, equip and reload check, use the [isolated live acceptance instructions](../../../../../docs/verification/orbit-base-builder.md). The live probe case uses Blue and Ivory and compares the shell, band and ceramic insulator against the saved image.

## Sources

Built-in ImageGen produced both 1536 × 1024 originals. The model revision was unavailable. The finish used the selected study as its only image input. Free artwork under CC BY-SA 4.0 within the repository artwork scope, attributed to Orbit Imperium contributors / Unbought Games, LLC.

| Original        | SHA-256                                                            |
| --------------- | ------------------------------------------------------------------ |
| shape-study.png | `73b94b427381f2d37d3eaeec68a8e34485047513beb4b026a5591f4243a51764` |
| finish.png      | `4f228992ed95b93a64da56718232602b53b7682ea0132a0a4758648b29dfe375` |

### Shape prompt

Use case: stylized-concept. Create ONE new original Espionage Probe for Orbit Imperium's Orbit Base fleet. Very close in silhouette and engineering spirit to Sputnik 1: a small, unmistakably round metal sphere with EXACTLY FOUR long straight slender trailing whip antennas. The character is anonymous, thrifty and official. Imagine the Imperial Survey Office issues ten thousand of these little radio beacons, each assigned an inventory number. A silent uncrewed instrument. No camera whatsoever. No lens or eye, no glass, no black circular apertures on the sphere, no face, no dish, no solar panels, no wings, no large engines, no rockets, no fantasy effects.
Shared framing: One complete object, hovering alone against seamless flat dark charcoal #191b1e. Landscape 3:2 frame. Elevated three-quarter fleet catalog view. The ball is at LOWER LEFT of composition, antennas trail diagonally up and to the RIGHT like the tail of a comet, appreciably splayed at different angles. Attach all FOUR antennas at separate visible sockets along the rear hemisphere. Show four distinctly readable separated rods with four individually visible tips, spaced over the right side of the frame. No crossed, bent, cut-off or floating parts. Clear 6 percent empty margin around full silhouette including entire antenna tips. Allow the sphere itself to fill about half the frame height, make it visually substantial. Art direction: beautiful physical miniature studio photography for a classic industrial sci-fi strategy game, very tactile machined metal, exquisitely finished and restrained. Entirely grayscale study. Softbox key overhead left, soft reflected fill on underside, fine rim highlights, tiny amounts of honest wear. Readable at a 96 pixel thumbnail. No scenery, floor, shadows on background, stars, trails, lettering, graphics, flags, logos, captions, watermark or additional views.
Variant direction: A rugged imperial production variant. Keep a very round SPHERICAL silhouette, but built like an extraordinarily precise old marine instrument. One stout DARK ribbed metal equatorial service belt wrapping the globe between two banks of light gray satin enamel curved shell plates shaped like orange wedges. The belt has several small identical chunky rectangular silver over-center locking clasps. Broad convex spherical plates, clean calm unbroken surfaces, one little metal barcode inventory tab riveted on a near plate. A narrow gap at the back reveals stacked heat fins. The four splayed trailing whip antennas have especially distinct short chunky ribbed ceramic insulators at the roots and thicker dark steel shafts tipped in tiny pale metal beads. Make the rods about 1.4 ball diameters long. A sturdy little government-issued radio buoy. Striking, instantly legible one dark band around a pale globe and four whiskers. No extraneous greebles or appendages.

### Finish prompt

Edit this exact Census probe into a finished Orbit Base ship inventory miniature on real transparent alpha. Preserve this exact design, angle, proportions, orientation, hardware, composition, and especially all four antennas with all four ball tips visible and comfortably inside the frame, aiming diagonally toward the upper right. Preserve the round segmented sphere, the same barcode plate, and the service belt with three visible silver latches, same insulators and antenna arrangement. Change ONLY materials and background: a rich medium dusty naval steel BLUE enamel on all the curved spherical shell panels above and below the belt, a contrasting warm ochre GOLD enamel on the broad ribbed equatorial belt all the way around the middle of the ball. Keep porcelain insulators ivory, latches, rivets and plate bright bare silver, rear fins dark, rods and tips bright polished silver for visibility. Lovely highlights, tactile enamel, subtle wear as in the original. Maintain broad clear uninterrupted areas on shell. No other markings or stripes. Single complete ship. No glow or exhaust, no extra parts, no lettering. Remove dark background entirely including between antennas. Wide 3:2 transparent PNG cutout.
