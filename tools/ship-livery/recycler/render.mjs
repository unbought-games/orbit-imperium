import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import sharp from 'sharp'
import { loadPackage } from '../../ship-appearance/assets.mjs'
import { decodePackagePng } from '../../../packages/ship-appearance/png.mjs'
import { renderRecycler } from './compose.mjs'

export const study = new URL(
  '../../../art/orbit-base/ships/v1/recycler-magnetic-cradle/',
  import.meta.url,
)
export async function loadRecycler() {
  const asset = await loadPackage('orbit-base-recycler', 'v1')
  const root = new URL('wrecks/v1/', study)
  const kit = JSON.parse(await readFile(new URL('plates.json', root)))
  if (
    kit.version !== 1 ||
    kit.masterSha256 !== asset.manifest.maps.source.sha256
  )
    throw Error('Debris plates belong to a different cradle revision')
  const plates = {}
  for (const [key, plate] of Object.entries(kit.loads)) {
    const { x, y, width, height } = plate
    if (
      ![x, y, width, height].every(Number.isSafeInteger) ||
      x < 0 ||
      y < 0 ||
      width < 1 ||
      height < 1 ||
      x + width > asset.manifest.width ||
      y + height > asset.manifest.height
    )
      throw Error('Debris plate exceeds its registered view')
    const loaded = { x, y, width, height }
    for (const role of ['sprite', 'contact']) {
      const bytes = await readFile(new URL(plate[role].file, root))
      if (
        createHash('sha256').update(bytes).digest('hex') !== plate[role].sha256
      )
        throw Error('Debris plate checksum differs: ' + key + ' ' + role)
      loaded[role] = await decodePackagePng(bytes, width, height)
    }
    plates[key] = loaded
  }
  return { asset, plates }
}
export async function exampleEmblem() {
  const svg = await readFile(
    new URL(
      '../../../crates/application/assets/insignias/forge-starwing.svg',
      import.meta.url,
    ),
    'utf8',
  )
  const { info, data } = await sharp(
    Buffer.from(svg.replace('viewBox="0 0 100 108"', 'viewBox="23 27 54 48"')),
  )
    .resize(220, 196)
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true })
  return { width: info.width, height: info.height, pixels: data }
}
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [recipePath, outputPath] = process.argv.slice(2)
  if (!recipePath || !outputPath)
    throw Error('Pass a local recipe JSON file and an output PNG path')
  const recipe = JSON.parse(await readFile(recipePath))
  const { asset, plates } = await loadRecycler()
  const pixels = renderRecycler(
    asset,
    plates,
    recipe,
    recipe.emblem ? await exampleEmblem() : null,
  )
  const { width, height } = asset.manifest
  await sharp(pixels, { raw: { width, height, channels: 4 } })
    .png()
    .toFile(outputPath)
}
