// Separate the two enamels on the registered Census finish, offline only.
import { Buffer } from 'node:buffer'
import { createHash } from 'node:crypto'
import { readFile, writeFile } from 'node:fs/promises'
import { URL } from 'node:url'
import sharp from 'sharp'
import { linear, srgb } from '../../../../../packages/ship-appearance/math.mjs'

const file = (name) => new URL(name, import.meta.url)
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex')
const finish = await readFile(file('finish.png'))
if (
  hash(finish) !==
  '4f228992ed95b93a64da56718232602b53b7682ea0132a0a4758648b29dfe375'
)
  throw Error('Census paint regions require the original finish')
const {
  data: source,
  info: { width, height },
} = await sharp(finish)
  .ensureAlpha()
  .raw()
  .toBuffer({ resolveWithObject: true })
const raw = { width, height, channels: 4 }
const material = Buffer.alloc(source.length)
const reference = ['#416083', '#d99521']
const lut = Array.from({ length: 256 }, (_, i) => linear(i / 255))
const swatches = reference.map((hex) =>
  Array.from(Buffer.from(hex.slice(1), 'hex'), (v) => lut[v]),
)
const limit = (v) => Math.min(1, Math.max(0, v))

for (let i = 0; i < source.length; i += 4) {
  // Clear the exterior haze, retaining partial coverage along the thin aerials.
  const alpha = Math.round(255 * limit((source[i + 3] - 10) / 233))
  if (!alpha) {
    source.fill(0, i, i + 4)
    continue
  }
  source[i + 3] = alpha
  const x = (i / 4) % width,
    y = Math.floor(i / 4 / width)
  // Bound pigment detection to the globe so warm ceramic insulators cannot
  // pick up the gold dye. The inventory plate and catches are neutral metal.
  if (((x - 325) / 291) ** 2 + ((y - 650) / 305) ** 2 > 1) continue
  const r = source[i],
    b = source[i + 2]
  const band = r > b
  if (band && (y < 605 || y > 784)) continue
  // Pigment strength separates neutral buckles, seams and worn edges from
  // enamel even in shadow. Preserve the neutral component of specular light.
  const purity = Math.abs(r - b) / (Math.max(r, b) + 12)
  const coverage = band
    ? limit((purity - 0.15) / 0.18)
    : limit((purity - 0.055) / 0.075)
  if (!coverage) continue
  const channel = Number(band)
  material[i + channel] = Math.round(255 * coverage)
  material[i + 3] = 255
  const swatch = swatches[channel]
  const diffuse = Math.min(1.55, (lut[b] - lut[r]) / (swatch[2] - swatch[0]))
  const reflection = Math.max(
    0,
    lut[band ? b : r] - diffuse * swatch[band ? 2 : 0],
  )
  for (let c = 0; c < 3; c++) {
    const paint = diffuse * swatch[c] + reflection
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
      masterSha256: hash(master),
      width,
      height,
      reference,
    },
    null,
    2,
  ) + '\n',
)
