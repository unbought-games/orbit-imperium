// Offline material drawing for Standard. Never infer paint from a player's dyes.
import { Buffer } from 'node:buffer'
import { createHash } from 'node:crypto'
import { readFile, writeFile } from 'node:fs/promises'
import { URL } from 'node:url'
import sharp from 'sharp'
import { linear, srgb } from '../../../../../packages/ship-appearance/math.mjs'

const file = (name) => new URL(name, import.meta.url)
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex')
const standard = await readFile(file('standard.png'))
if (
  hash(standard) !==
  '87d68de331754446fa879e59ec8f27d835279a65d0d1384a05a007e6ee749dad'
)
  throw Error('Solar Satellite regions require the selected Standard painting')
const {
  data: source,
  info: { width, height },
} = await sharp(standard).raw().toBuffer({ resolveWithObject: true })
const raw = { width, height, channels: 4 }
const regions = await sharp(await readFile(file('regions.svg')))
  .raw()
  .toBuffer()
const material = Buffer.alloc(source.length)
const limit = (v) => Math.min(1, Math.max(0, v))
const reference = ['#e7dacb', '#caa368']
const lut = Array.from({ length: 256 }, (_, i) => linear(i / 255))
const swatches = reference.map((hex) =>
  Array.from(Buffer.from(hex.slice(1), 'hex'), (v) => lut[v]),
)

for (let i = 0; i < source.length; i += 4) {
  // The generated matte leaves a few levels of haze outside the silhouette.
  const alpha = Math.round(255 * limit((source[i + 3] - 10) / 233))
  if (!alpha) {
    source.fill(0, i, i + 4)
    continue
  }
  source[i + 3] = alpha
  if (!regions[i + 3]) continue
  const r = source[i],
    b = source[i + 2]
  // Separate warm brass from the steel fittings, corner caps and cool cells.
  const warmth = (r - b) / (r + 12)
  const shell = regions[i] > 127
  const channel = shell ? 0 : 1
  const coverage =
    (((regions[i + 3] / 255) * regions[i + channel]) / 255) *
    (shell ? 1 : limit((warmth - 0.12) / 0.1))
  if (!coverage) continue
  material[i + channel] = Math.round(255 * coverage)
  material[i + 3] = 255

  // The enamel darkens to warm brown on the side wall. Retain the measured
  // illumination but bind each paint to a single pigment, keeping highlights
  // neutral so a dark replacement doesn't inherit the original gold.
  const swatch = swatches[channel]
  const green = lut[source[i + 1]]
  const shine = shell
    ? Math.max(0, green - 0.7) * 0.7
    : Math.max(0, lut[b] - 0.225 * lut[r]) * 1.28
  const diffuse = Math.min(
    Math.max(0, green - shine) / swatch[1],
    (1 - shine) / swatch[0],
  )
  for (let c = 0; c < 3; c++) {
    const paint = swatch[c] * diffuse + shine
    source[i + c] = srgb(lut[source[i + c]] * (1 - coverage) + coverage * paint)
  }
}
const master = await sharp(source, { raw }).png().toBuffer()
await writeFile(file('master.png'), master)
await sharp(material, { raw }).png().toFile(file('livery.png').pathname)
await writeFile(
  file('paint.json'),
  JSON.stringify(
    { masterSha256: hash(master), width, height, reference },
    null,
    2,
  ) + '\n',
)
