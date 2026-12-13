import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import sharp from 'sharp'
import { loadPackage } from '../../ship-appearance/assets.mjs'
import { decodePackagePng } from '../../../packages/ship-appearance/png.mjs'
import { renderShipPixels } from '../../../packages/ship-appearance/index.mjs'
import { exampleEmblem } from '../recycler/render.mjs'

export const study = new URL(
  '../../../art/orbit-base/ships/v1/colony-ship/',
  import.meta.url,
)
export async function loadColonyShip() {
  const asset = await loadPackage(
    'orbit-base-colony-ship',
    'v1',
    fileURLToPath(study),
  )
  const root = new URL('habitats/v1/', study)
  const { masterSha256, x, y, width, height, plates } = JSON.parse(
    await readFile(new URL('layout.json', root)),
  )
  if (
    masterSha256 !== asset.manifest.maps.source.sha256 ||
    ![x, y, width, height].every(Number.isSafeInteger) ||
    x < 0 ||
    y < 0 ||
    width < 1 ||
    height < 1 ||
    x + width > asset.manifest.width ||
    y + height > asset.manifest.height
  )
    throw Error('Invalid Colony Ship habitat registration')
  const habitats = new Map()
  for (const [id, hash] of Object.entries(plates)) {
    const bytes = await readFile(new URL(id + '.png', root))
    if (createHash('sha256').update(bytes).digest('hex') !== hash)
      throw Error('Habitat plate mismatch: ' + id)
    habitats.set(id, await decodePackagePng(bytes, width, height))
  }
  return { asset, habitats, x, y, width, height }
}

export function renderColonyShip(
  { asset, habitats, x, y, width, height },
  recipe = {},
  texture = null,
) {
  const {
    v = 1,
    habitat = 'river-valley',
    primary = asset.manifest.reference[0],
    accent = asset.manifest.reference[1],
    emblem = false,
  } = recipe
  if (v !== 1 || !(habitat === 'river-valley' || habitats.has(habitat)))
    throw Error('Unknown Colony Ship recipe or habitat')
  if (typeof emblem !== 'boolean' || (emblem && !texture))
    throw Error('An enabled marking needs an emblem texture')
  const result = renderShipPixels(
    asset,
    { primary, accent },
    emblem ? { texture, placement: 'near-wing', treatment: 'layers' } : null,
  )
  if (habitat === 'river-valley') return result
  const plate = habitats.get(habitat)
  for (let row = 0; row < height; row++)
    for (let col = 0; col < width; col++) {
      const i = 4 * (row * width + col)
      if (!plate[i + 3]) continue
      const p = 4 * ((row + y) * asset.manifest.width + col + x)
      for (let c = 0; c < 3; c++) result[p + c] = plate[i + c]
    }
  return result
}
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [input, output] = process.argv.slice(2)
  if (!input || !output)
    throw Error('Pass a local recipe JSON file and an output PNG path')
  const recipe = JSON.parse(await readFile(input))
  const kit = await loadColonyShip()
  const pixels = renderColonyShip(
    kit,
    recipe,
    recipe.emblem ? await exampleEmblem() : null,
  )
  const { width, height } = kit.asset.manifest
  await sharp(pixels, { raw: { width, height, channels: 4 } })
    .png()
    .toFile(output)
}
