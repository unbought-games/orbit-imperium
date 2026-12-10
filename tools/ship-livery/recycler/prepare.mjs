// Freeze the paint selections and the camera registration. Only this step needs the donor paintings.
import { createHash } from 'node:crypto'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import sharp from 'sharp'

const root = new URL(
  '../../../art/orbit-base/ships/v1/recycler-magnetic-cradle/',
  import.meta.url,
)
const file = (name) => new URL(name, root)
const config = JSON.parse(await readFile(file('paint.json')))
const master = await readFile(file('master.png'))
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex')
if (hash(master) !== config.masterSha256)
  throw Error('Recycler drawing and master revision differ')
const raw = { width: config.width, height: config.height, channels: 4 }
const pixels = await sharp(master).ensureAlpha().raw().toBuffer()
const protectedMetal = await sharp(file('protected.svg').pathname)
  .ensureAlpha()
  .raw()
  .toBuffer()
const guide = Buffer.alloc(pixels.length)
const clamp = (value) => Math.max(0, Math.min(1, value))
for (let p = 0; p < pixels.length; p += 4) {
  const r = pixels[p],
    g = pixels[p + 1],
    b = pixels[p + 2]
  if (pixels[p + 3] < 16) continue
  guide[p] = Math.round(255 * clamp(((b - r) / (b + 10) - 0.14) / 0.25))
  guide[p + 1] = Math.round(
    255 * clamp(((r - b) / (r + 10) - 0.3) / 0.25) * clamp((r - g - 8) / 24),
  )
  guide[p + 2] = protectedMetal[p + 3]
  guide[p + 3] = 255
}
await sharp(guide, { raw }).png().toFile(file('livery.png').pathname)

const layout = JSON.parse(await readFile(file('wrecks/layout.json')))
const scale = (value) => Math.round((value * raw.width) / layout.viewWidth)
const outline = Buffer.from(
  `<svg width="${raw.width}" height="${raw.height}" viewBox="0 0 800 400"><polygon fill="white" points="${layout.frontOutline}"/></svg>`,
)
const front = await sharp(outline).ensureAlpha().raw().toBuffer()
const out = new URL('wrecks/v1/', root)
await mkdir(out, { recursive: true })
const plates = { version: 1, masterSha256: config.masterSha256, loads: {} }
async function save(name, data, info) {
  const bytes = await sharp(data, { raw: info }).png().toBuffer()
  await writeFile(new URL(name, out), bytes)
  return { file: name, sha256: hash(bytes) }
}
for (const [id, seat] of Object.entries(layout.loads)) {
  const donor = await readFile(file('wrecks/sources/' + id + '.png'))
  const rotated = await sharp(donor)
    .rotate(seat.angle ?? 0, { background: '#00000000' })
    .png()
    .toBuffer()
  const sprite = await sharp(rotated)
    .trim({ threshold: 8 })
    .resize(scale(seat.width))
    .ensureAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true })
  const shadow = await sharp(sprite.data, { raw: sprite.info })
    .extractChannel(3)
    .blur(scale(2))
    .raw()
    .toBuffer()
  const dx = scale(3),
    dy = scale(6),
    x = scale(seat.x),
    y = scale(seat.y)
  const width = sprite.info.width + dx,
    height = sprite.info.height + dy
  const pigment = Buffer.alloc(width * height * 4),
    contact = Buffer.alloc(pigment.length)
  for (let row = 0; row < height; row++) {
    if (row < sprite.info.height) {
      const offset = row * sprite.info.width * 4
      sprite.data.copy(
        pigment,
        row * width * 4,
        offset,
        offset + sprite.info.width * 4,
      )
    }
    for (let col = 0; col < width; col++) {
      const i = 4 * (row * width + col)
      contact[i] = front[4 * ((y + row) * raw.width + x + col) + 3]
      if (col >= dx && row >= dy)
        contact[i + 1] = shadow[(row - dy) * sprite.info.width + col - dx]
      contact[i + 3] = 255
    }
  }
  const info = { width, height, channels: 4 }
  plates.loads[id] = {
    x,
    y,
    width,
    height,
    donorSha256: hash(donor),
    sprite: await save(id + '.png', pigment, info),
    contact: await save(id + '-contact.png', contact, info),
  }
}
await writeFile(
  new URL('plates.json', out),
  JSON.stringify(plates, null, 2) + '\n',
)
