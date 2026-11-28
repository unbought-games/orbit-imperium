// Prepare the two-tone beauty once, keeping the exact selected silhouette and lighting.
// The game only reads the compiled package and never needs the concept photograph.
import { readFile, writeFile } from 'node:fs/promises'
import { createHash } from 'node:crypto'
import sharp from 'sharp'
import { linear, srgb } from '../../../../../packages/ship-appearance/math.mjs'

const path = (name) => new URL(name, import.meta.url)
const concept = await readFile(path('shape-studies/10-bombardier-beetle.png'))
const {
  data: source,
  info: { width, height },
} = await sharp(concept)
  .removeAlpha()
  .raw()
  .toBuffer({ resolveWithObject: true })
const guide = await sharp(path('livery.svg').pathname)
  .removeAlpha()
  .raw()
  .toBuffer()
const reference = ['#8194a8', '#cca66d']
const linearSwatch = (hex) =>
  Array.from(Buffer.from(hex.slice(1), 'hex'), (c) => linear(c / 255))
const [primary, accent] = reference.map(linearSwatch)
const neutral = linearSwatch('#b6aa9b')
const luminance = ([r, g, b]) => 0.2126 * r + 0.7152 * g + 0.0722 * b
const neutralLuminance = luminance(neutral)
const lut = Array.from({ length: 256 }, (_, c) => linear(c / 255))
const raw = { width, height, channels: 4 }
const beauty = Buffer.alloc(width * height * 4)
const hold = Buffer.alloc(width * height)
// Only the background and the recessed blue engine are navy in this photograph.
for (let y = 0; y < height; y++) {
  for (let x = 0; x < width; x++) {
    const k = y * width + x,
      i = 3 * k
    const insideEngine = x >= 1408 && x <= 1494 && y >= 215 && y <= 306
    hold[k] = insideEngine || source[i + 2] - source[i] < 6 ? 255 : 0
  }
}
// Estimate edge coverage against the local background and pull its navy out of
// partially covered pixels. Opaque interior pixels keep the original texture.
for (let y = 2; y < height - 2; y++) {
  for (let x = 2; x < width - 2; x++) {
    const k = y * width + x,
      i = 3 * k,
      o = 4 * k
    let alpha = hold[k] / 255
    const rgb = Array.from(source.subarray(i, i + 3))
    if (
      [k - 2, k + 2, k - 2 * width, k + 2 * width].some(
        (n) => hold[n] !== hold[k],
      )
    ) {
      let bestInside = Infinity,
        bestOutside = Infinity,
        inside,
        outside
      for (let dy = -4; dy <= 4; dy++)
        for (let dx = -4; dx <= 4; dx++) {
          const n = k + dx + dy * width
          if (n < 0 || n >= hold.length) continue
          const dist = dx * dx + dy * dy
          const p = n * 3
          if (hold[n] && source[p] - source[p + 2] >= 5 && dist < bestInside) {
            inside = p
            bestInside = dist
          } else if (
            !hold[n] &&
            source[p + 2] - source[p] >= 13 &&
            dist < bestOutside
          ) {
            outside = p
            bestOutside = dist
          }
        }
      if (inside !== undefined && outside !== undefined) {
        let dot = 0,
          length = 0
        for (let c = 0; c < 3; c++) {
          const delta = source[inside + c] - source[outside + c]
          dot += (rgb[c] - source[outside + c]) * delta
          length += delta * delta
        }
        alpha = Math.max(0, Math.min(1, dot / Math.max(1, length)))
        for (let c = 0; c < 3 && alpha > 0; c++)
          rgb[c] = Math.round(
            Math.max(
              0,
              Math.min(
                255,
                (rgb[c] - (1 - alpha) * source[outside + c]) / alpha,
              ),
            ),
          )
      }
    }
    if (alpha < 0.008) continue
    const p = guide[i] / 255,
      a = guide[i + 1] / 255
    // Use the selected miniature's lightness for both coatings. Only a little
    // of its warm weathering belongs in their fixed reflection at very dark dyes.
    const original = rgb.map((value) => lut[value])
    const illumination = luminance(original) / neutralLuminance
    for (let c = 0; c < 3; c++) {
      const pigment = p * primary[c] + a * accent[c]
      const wear = original[c] - illumination * neutral[c]
      const reflection = 0.055 * luminance(original) + 0.08 * wear
      beauty[o + c] = srgb(
        (1 - p - a) * original[c] +
          0.945 * illumination * pigment +
          (p + a) * reflection,
      )
    }
    beauty[o + 3] = Math.round(255 * alpha)
  }
}
const master = await sharp(beauty, { raw }).png().toBuffer()
await writeFile(path('master.png'), master)
const masterSha256 = createHash('sha256').update(master).digest('hex')
await writeFile(
  path('paint.json'),
  JSON.stringify({ masterSha256, width, height, reference }, null, 2) + '\n',
)
