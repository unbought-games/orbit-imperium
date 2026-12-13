import { createHash } from 'node:crypto'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import sharp from 'sharp'
import { developPlate, mount } from './optics.mjs'

const file = (name) => new URL(name, import.meta.url)
const digest = (bytes) => createHash('sha256').update(bytes).digest('hex')
const { width, height, masterSha256 } = JSON.parse(
  await readFile(file('paint.json')),
)
const raw = { width, height, channels: 4 }
const master = await readFile(file('master.png'))
if (digest(master) !== masterSha256)
  throw Error('Material drawing belongs to another ship')
const source = await sharp(master).raw().toBuffer()
const regions = await sharp(file('regions.svg').pathname)
  .ensureAlpha()
  .raw()
  .toBuffer()
const nearby = await sharp(regions, { raw }).blur(4).raw().toBuffer()
const windows = await sharp(file('habitats/windows.svg').pathname, {
  density: 288,
})
  .resize(mount.width, mount.height)
  .ensureAlpha()
  .raw()
  .toBuffer()
const material = Buffer.alloc(source.length)
const limit = (x) => Math.min(1, Math.max(0, x))
for (let i = 0; i < source.length; i += 4) {
  material[i + 3] = 255
  if (
    source[i + 3] < 16 ||
    regions[i + 2] > 127 ||
    !(regions[i] + regions[i + 1])
  )
    continue
  const x = ((i / 4) % width) - mount.x,
    y = Math.floor(i / 4 / width) - mount.y
  if (
    x >= 0 &&
    x < mount.width &&
    y >= 0 &&
    y < mount.height &&
    windows[(mount.width * y + x) * 4 + 3]
  )
    continue
  // Only refine the two paints along authored part edges. Blue in the
  // drawing is a hard exclusion for bare hardware near the warm paint.
  const warm = (source[i] - source[i + 2]) / (source[i] + source[i + 2] + 1)
  const gold = nearby[i + 1] > 12 ? limit((warm - 0.022) / 0.061) : 0
  const hull = regions[i] / 255
  const edge = limit((source[i + 1] - 40) / 40)
  const paint = nearby[i] + nearby[i + 1] < 250 ? edge : 1
  material[i] = Math.round(255 * paint * (1 - gold) * hull)
  material[i + 1] = Math.round(255 * paint * gold)
}
await sharp(material, { raw }).png().toFile(file('livery.png').pathname)

// Register each window once with its final reflection and shadow. Alpha marks
// ownership here, not opacity. The final ship keeps the original glass alpha.
const shade = await sharp(windows, {
  raw: { width: mount.width, height: mount.height, channels: 4 },
})
  .blur(10)
  .raw()
  .toBuffer()
const gloss = await sharp(file('habitats/reflection.svg').pathname, {
  density: 288,
})
  .resize(mount.width, mount.height)
  .blur(0.75)
  .ensureAlpha()
  .raw()
  .toBuffer()
const inputs = JSON.parse(await readFile(file('habitats/sources.json')))
const layout = {
  masterSha256,
  ...mount,
  plates: {},
}
await mkdir(file('habitats/v1/'), { recursive: true })
for (const [name, sha] of Object.entries(inputs)) {
  const bytes = await readFile(file('habitats/' + name))
  if (digest(bytes) !== sha) throw Error('Habitat source mismatch: ' + name)
  const texture = await sharp(bytes)
    .removeAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true })
  const id = name.slice(0, -4)
  const plate = developPlate(source, width, windows, shade, gloss, texture, id)
  const png = await sharp(plate, {
    raw: { width: layout.width, height: layout.height, channels: 4 },
  })
    .png()
    .toBuffer()
  await writeFile(file('habitats/v1/' + name), png)
  layout.plates[id] = digest(png)
}
await writeFile(
  file('habitats/v1/layout.json'),
  JSON.stringify(layout, null, 2) + '\n',
)
