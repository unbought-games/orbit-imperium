// Compile each fixed load into the normal Hangar package contract. Its skin ID pins the load on save.
import { createHash } from 'node:crypto'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { join } from 'node:path'
import sharp from 'sharp'
import { packageRoot } from '../../ship-appearance/assets.mjs'
import { validateManifest } from '../../../packages/ship-appearance/validation.mjs'
import { loadRecycler, study } from './render.mjs'
import { renderRecycler } from './compose.mjs'

const { asset, plates } = await loadRecycler()
const digest = (bytes) => createHash('sha256').update(bytes).digest('hex')
const base = join(packageRoot, asset.manifest.id, asset.manifest.revision)
const raw = {
  width: asset.manifest.width,
  height: asset.manifest.height,
  channels: 4,
}
const index = JSON.parse(
  await readFile(new URL('wrecks/v1/plates.json', study)),
)
for (const [load, plate] of Object.entries(plates)) {
  const manifest = structuredClone(asset.manifest)
  manifest.id += '-' + load
  manifest.provenance.authoring = 'tools/ship-livery/recycler/install-loads.mjs'
  manifest.provenance.inputs['wrecks/v1/' + index.loads[load].sprite.file] =
    index.loads[load].sprite.sha256
  manifest.provenance.inputs['wrecks/v1/' + index.loads[load].contact.file] =
    index.loads[load].contact.sha256
  const dir = join(packageRoot, manifest.id, manifest.revision)
  await mkdir(dir, { recursive: true })
  const source = renderRecycler(asset, plates, { load })
  const material = Buffer.from(asset.material)
  // Restrict hull dye to the fraction of the composited pixel contributed by
  // visible enamel. Solid wreck interiors own their donor paint and markings.
  for (let row = 0; row < plate.height; row++)
    for (let col = 0; col < plate.width; col++) {
      const i = 4 * (row * plate.width + col)
      const p = 4 * ((row + plate.y) * raw.width + col + plate.x)
      const hullAlpha = asset.source[p + 3] / 255
      const clearance = 1 - (plate.contact[i] / 255) * hullAlpha
      const wreckAlpha = (plate.sprite[i + 3] / 255) * clearance
      const shade = (plate.contact[i + 1] / 255) * 0.45 * clearance
      if (!wreckAlpha && !shade) continue
      const remainingHull = hullAlpha * (1 - wreckAlpha)
      const alpha = wreckAlpha + remainingHull
      material[p + 3] = alpha
        ? Math.round((material[p + 3] * remainingHull * (1 - shade)) / alpha)
        : 0
    }
  for (const [role, map] of Object.entries(manifest.maps)) {
    const pixels =
      role === 'source' ? source : role === 'material' ? material : null
    const bytes = pixels
      ? await sharp(pixels, { raw }).png().toBuffer()
      : await readFile(join(base, map.file))
    await writeFile(join(dir, map.file), bytes)
    map.sha256 = digest(bytes)
    map.bytes = bytes.length
  }
  await sharp(source, { raw })
    .resize(768)
    .webp({ lossless: true })
    .toFile(join(dir, 'preview.webp'))
  await writeFile(
    join(dir, 'manifest.json'),
    JSON.stringify(validateManifest(manifest), null, 2) + '\n',
  )
}
