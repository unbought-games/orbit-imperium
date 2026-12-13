import { mkdir, writeFile } from 'node:fs/promises'
import sharp from 'sharp'
import { loadColonyShip, renderColonyShip } from './render.mjs'
import { exampleEmblem } from '../recycler/render.mjs'

const kit = await loadColonyShip()
const emblem = await exampleEmblem()
const out = new URL('../../../test-results/colony/', import.meta.url)
await mkdir(out, { recursive: true })
const { width, height, reference } = kit.asset.manifest
const raw = { width, height, channels: 4 }
// Named paints from FREE_SHIP_DYES. Custom hex pairs below stress the transfer.
const ivory = '#e5dfce',
  graphite = '#30343b',
  blue = '#315caa',
  gold = '#d5a740',
  red = '#b83535',
  green = '#367d62'
const fleet = [
  ['River Valley', 'river-valley', green, ivory],
  ['Sunwell', 'sunwell', red, gold],
  ['Icefall', 'icefall', ivory, blue],
  ['Blue Haven', 'blue-haven', blue, ivory],
  ['Nightbloom', 'nightbloom', graphite, gold],
  ['Ember Isles', 'ember-isles', graphite, red],
]
const stress = [
  ['Reference', 'reference', ...reference],
  ['Hull only', 'hull', red, reference[1]],
  ['Accent only', 'accent', reference[0], green],
  ['Steel and Gold', 'steel', '#8395a6', gold],
  ['Pale', 'pale', '#faf6ee', '#3451ad'],
  ['Near black', 'dark', '#09090c', '#a3daf7'],
  ['Matching', 'matching', '#7145be', '#7145be'],
  ['Saturated', 'saturated', '#fa20a1', '#1bffa7'],
]
async function sheet(name, rows, columns, w, h, showHabitat) {
  const tiles = []
  const font = showHabitat ? 24 : 17
  for (const [index, [label, id, primary, accent]] of rows.entries()) {
    const recipe = {
      v: 1,
      habitat: showHabitat ? id : 'river-valley',
      primary,
      accent,
      emblem: showHabitat,
    }
    const image = await sharp(renderColonyShip(kit, recipe, emblem), { raw })
      .png()
      .toBuffer()
    await writeFile(new URL(id + '.png', out), image)
    if (showHabitat)
      await writeFile(
        new URL(id + '.json', out),
        JSON.stringify(recipe, null, 2) + '\n',
      )
    const left = (index % columns) * w,
      top = Math.floor(index / columns) * h
    const title =
      Buffer.from(`<svg width="${w}" height="72"><text x="24" y="30" font-family="sans-serif" font-size="${font}" fill="#f0f5fa">${label}</text>
  <text x="24" y="55" font-family="monospace" font-size="15" fill="#aec0d0">${primary} / ${accent}</text></svg>`)
    tiles.push(
      {
        input: await sharp(image)
          .resize(w - 32)
          .png()
          .toBuffer(),
        left: left + 16,
        top: top + 4,
      },
      { input: title, left, top: top + h - 71 },
      {
        input: await sharp(image).resize(96).png().toBuffer(),
        left: left + w - 118,
        top: top + h - 72,
      },
    )
  }
  await sharp({
    create: {
      width: w * columns,
      height: h * Math.ceil(rows.length / columns),
      channels: 3,
      background: '#101a26',
    },
  })
    .composite(tiles)
    .png()
    .toFile(new URL(name + '.png', out).pathname)
}
await sheet('fleet', fleet, 2, 720, 540, true)
await sheet('controls', stress, 4, 390, 320, false)
console.log(out.pathname)
