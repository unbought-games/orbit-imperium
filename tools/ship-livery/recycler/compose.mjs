import { renderShipPixels } from '../../../packages/ship-appearance/index.mjs'

// The caller supplies the current empire texture. The captured fragment always keeps its donor finish.
export function renderRecycler(asset, plates, recipe, texture = null) {
  const {
    v = 1,
    load = 'empty',
    primary = asset.manifest.reference[0],
    accent = asset.manifest.reference[1],
    emblem = false,
  } = recipe
  if (v !== 1 || !(load === 'empty' || Object.hasOwn(plates, load)))
    throw Error('Unknown Recycler recipe version or debris load')
  if (typeof emblem !== 'boolean' || (emblem && !texture))
    throw Error('An enabled Recycler marking requires an empire emblem texture')
  const result = renderShipPixels(
    asset,
    { primary, accent },
    emblem ? { texture, treatment: 'layers', placement: 'near-wing' } : null,
  )
  if (load === 'empty') return result

  const { x, y, width, height, sprite, contact } = plates[load]
  for (let row = 0; row < height; row++)
    for (let col = 0; col < width; col++) {
      const i = 4 * (row * width + col)
      const p = 4 * ((row + y) * asset.manifest.width + col + x)
      const back = result[p + 3] / 255
      const visible = 1 - (contact[i] / 255) * back
      const a = (sprite[i + 3] / 255) * visible
      const shade = (contact[i + 1] / 255) * 0.45 * visible
      if (!a && !shade) continue
      const combined = a + back * (1 - a)
      if (!combined) continue
      for (let c = 0; c < 3; c++)
        result[p + c] =
          (sprite[i + c] * a + result[p + c] * (1 - shade) * back * (1 - a)) /
          combined
      result[p + 3] = combined * 255
    }
  return result
}
