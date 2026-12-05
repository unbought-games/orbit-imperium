// Offline separation of the two enamels on the registered cargo finish studies.
import { Buffer } from 'node:buffer'
import { URL } from 'node:url'
import { createHash } from 'node:crypto'
import { readFile, writeFile } from 'node:fs/promises'
import sharp from 'sharp'
import { linear, srgb } from '../../../../packages/ship-appearance/math.mjs'

const reference = ['#146b76', '#df9223']
const swatches = reference.map((hex) =>
  Array.from(Buffer.from(hex.slice(1), 'hex'), (v) => linear(v / 255)),
)
const limit = (v) => Math.max(0, Math.min(1, v))
const lut = Array.from({ length: 256 }, (_, i) => linear(i / 255))

const file = (name) => new URL('small-cargo-tug/' + name, import.meta.url)
const { data: source, info } = await sharp(file('finish.png').pathname)
  .ensureAlpha()
  .raw()
  .toBuffer({ resolveWithObject: true })
const { width, height } = info
const raw = { width, height, channels: 4 }
const { data: guide, info: guideInfo } = await sharp(
  await readFile(file('regions.svg')),
)
  .ensureAlpha()
  .raw()
  .toBuffer({ resolveWithObject: true })
if (guideInfo.width !== width || guideInfo.height !== height)
  throw Error('Cargo guide dimensions differ from the finish')
const material = Buffer.alloc(source.length)
for (let i = 0; i < source.length; i += 4) {
  // Remove the faint exterior matte. Restore solid surfaces to full opacity.
  const alpha = Math.round(255 * limit((source[i + 3] - 10) / 239))
  if (!alpha) {
    source.fill(0, i, i + 4)
    continue
  }
  source[i + 3] = alpha
  material[i + 3] = 255
  const [r, g, b] = source.subarray(i, i + 3)
  const cargo = r > b
  const region = guide[i + Number(cargo)] / 255
  // Compare relative chroma to preserve shaded enamel and exclude neutral
  // catches, lifting eyes, door locks, grilles and worn metal.
  const purity = cargo
    ? (r - b) / (r + 12)
    : (Math.min(b, g) - r) / (Math.min(b, g) + 12)
  const coverage = region * limit((purity - 0.16) / 0.2)
  if (!coverage) continue
  material[i + Number(cargo)] = Math.round(255 * coverage)
  const swatch = swatches[Number(cargo)]
  // Separate neutral reflection from body illumination before calibrating
  // highly saturated paint. A clipped blue/red source channel cannot measure
  // the illumination on gold/teal, respectively.
  const reflected = lut[cargo ? b : r]
  const light = cargo
    ? (0.55 * lut[r] + 0.45 * lut[g]) / 0.67
    : (0.65 * lut[g] + 0.35 * lut[b]) / 0.155
  const diffuse = Math.min(1.55, Math.max(0, light - reflected))
  for (let c = 0; c < 3; c++) {
    const paint = diffuse * swatch[c] + reflected
    source[i + c] = srgb(lut[source[i + c]] * (1 - coverage) + coverage * paint)
  }
}
const master = await sharp(source, { raw }).png().toBuffer()
await writeFile(file('master.png'), master)
await sharp(material, { raw }).png().toFile(file('livery.png').pathname)
await writeFile(
  file('paint.json'),
  JSON.stringify(
    {
      masterSha256: createHash('sha256').update(master).digest('hex'),
      width,
      height,
      reference,
    },
    null,
    2,
  ) + '\n',
)
