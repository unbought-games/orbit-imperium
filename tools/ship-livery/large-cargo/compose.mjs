import { renderShipPixels } from '../../../packages/ship-appearance/index.mjs'
import { renderFinish } from '../../../packages/ship-appearance/finish.mjs'

import layout from '../../../art/orbit-base/ships/v1/large-cargo-freighter/forward-bay/layout.json' with { type: 'json' }

export const { mount } = layout

export function renderFreighter(asset, plates, texture, recipe) {
  const { primary, accent, load, emblem } = recipe
  const result = renderShipPixels(
    asset,
    { primary, accent },
    emblem ? { texture, treatment: 'layers', placement: 'paired' } : null,
  )
  if (load === 'container') return result
  const plate = plates[load]
  const patch = renderFinish(
    plate.source,
    plate.material,
    { colors: [primary, accent] },
    { ...mount, reference: asset.manifest.reference },
  )
  // The entire mount falls inside opaque stock geometry. The plate covers
  // the removed box and its receiver; the second receiver stays on its box.
  for (let y = 0; y < mount.height; y++) {
    for (let x = 0; x < mount.width; x++) {
      const i = 4 * (y * mount.width + x)
      const alpha = patch[i + 3] / 255
      if (!alpha) continue
      const j = 4 * ((mount.y + y) * asset.manifest.width + mount.x + x)
      for (let c = 0; c < 3; c++)
        result[j + c] += alpha * (patch[i + c] - result[j + c])
    }
  }
  return result
}
