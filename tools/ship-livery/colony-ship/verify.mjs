import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import {
  developPlate,
  mount,
} from '../../../art/orbit-base/ships/v1/colony-ship/optics.mjs'
import { loadColonyShip, renderColonyShip, study } from './render.mjs'
import { exampleEmblem } from '../recycler/render.mjs'

// Decoded RGBA of the six original habitat study PNGs before paint engineering.
const originals = {
  'river-valley':
    'f69a79304179df42f305d2537b9f14426cb3196a9c50fcf18a99d8286ab82d38',
  sunwell: '491cef47669bffdabf0735247c2c0ace46a47d597aa3306bb478d7fe019fb232',
  icefall: '68bf56a82404cb7cf24370bc6063ee3a6c5e144d6bb9b1548d4dacc6a2f8b531',
  'blue-haven':
    '6e82fab063b1efcd9c9f165ac2f662615806a58a9490fb01711296491d92d5dc',
  nightbloom:
    '0a062b59f84635938450fcb496153855f4665a8472f112473aa3a750baa35ff4',
  'ember-isles':
    '1644d994b7956105491f0d603be08aa1bd32ebd8bbae52c61d9151ee38fef702',
}
const kit = await loadColonyShip()
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex')
assert.equal(
  hash(await readFile(new URL('master.png', study))),
  kit.asset.manifest.maps.source.sha256,
)
assert.deepEqual(
  ['river-valley', ...kit.habitats.keys()].sort(),
  Object.keys(originals).sort(),
)
const emblem = await exampleEmblem()
const render = (recipe) => Buffer.from(renderColonyShip(kit, recipe, emblem))
const stock = render({})
// A one-pixel slit at the lower rim has full coverage but little surrounding
// light. The white insert used to wrap its shaded red channel to 254.
{
  const mask = Buffer.alloc(mount.width * mount.height * 4)
  const i = 4 * ((710 - mount.y) * mount.width + 868 - mount.x)
  mask[i + 3] = 255
  const shade = Buffer.alloc(mask.length)
  shade[i + 3] = 11
  const white = { info: { width: 2, height: 2 }, data: Buffer.alloc(12, 255) }
  const plate = developPlate(
    stock,
    kit.asset.manifest.width,
    mask,
    shade,
    Buffer.alloc(mask.length),
    white,
    'test',
  )
  assert.deepEqual([...plate.subarray(i, i + 4)], [0, 6, 11, 255])
}
const primary = '#e01b95',
  accent = '#00fb96'
const hull = render({ primary }),
  trim = render({ accent }),
  marked = render({ emblem: true })
const point = (x, y) => 4 * (y * 1536 + x)
const pixel = (image, p) => image.readUInt32BE(p)
for (const [expected, coords] of [
  [
    hull,
    [
      [245, 786],
      [531, 519],
      [1328, 286],
    ],
  ],
  [
    trim,
    [
      [340, 811],
      [338, 551],
      [619, 466],
      [633, 340],
      [721, 660],
      [810, 672],
      [1120, 316],
      [1348, 190],
      [1213, 154],
      [1282, 330],
    ],
  ],
  // Bridge, cabin lights, vents, glass reflections, feet, engine bells and impulse rings.
  [
    null,
    [
      [280, 675],
      [555, 600],
      [504, 688],
      [455, 493],
      [706, 582],
      [1163, 219],
      [1222, 228],
      [750, 230],
      [619, 412],
      [1095, 566],
      [758, 608],
      [1304, 138],
      [1335, 160],
      [1470, 214],
    ],
  ],
]) {
  for (const [x, y] of coords)
    for (const frame of [hull, trim]) {
      const p = point(x, y)
      assert.equal(
        pixel(frame, p) !== pixel(stock, p),
        frame === expected,
        'Dye ownership at ' + x + ',' + y,
      )
    }
}
let count = 0
for (let p = 0; p < stock.length; p += 4) {
  if (pixel(marked, p) === pixel(stock, p)) continue
  const x = (p / 4) % 1536,
    y = Math.floor(p / 4 / 1536)
  assert.ok(x >= 178 && x <= 229 && y >= 792 && y <= 862, 'Emblem escaped bow')
  count++
}
assert.ok(count > 300, 'No visible bow emblem')
const painted = render({ primary, accent, emblem: true })
for (const [habitat, golden] of Object.entries(originals)) {
  const original = render({ habitat })
  assert.equal(hash(original), golden, habitat + ' stock reconstruction')
  const changed = render({ habitat, primary, accent, emblem: true })
  const plate = kit.habitats.get(habitat)
  for (let p = 0; p < stock.length; p += 4) {
    const x = ((p / 4) % 1536) - kit.x,
      y = Math.floor(p / 4 / 1536) - kit.y
    const inside =
      plate &&
      x >= 0 &&
      y >= 0 &&
      x < kit.width &&
      y < kit.height &&
      plate[(y * kit.width + x) * 4 + 3]
    if (
      changed[p + 3] !== stock[p + 3] ||
      pixel(changed, p) !== pixel(inside ? original : painted, p) ||
      (inside && kit.asset.material[p + 3])
    )
      assert.fail(
        habitat +
          ' changed glass, alpha or hull at ' +
          (x + kit.x) +
          ',' +
          (y + kit.y),
      )
  }
}
assert.equal(hash(render({})), originals['river-valley'])
assert.throws(() => render({ habitat: 'missing' }), /Unknown/)
assert.throws(() => render({ v: 2 }), /Unknown/)
console.log(
  'All six original RGBA images, independent paint, protected hardware, glass, alpha, bow marking and habitat swaps passed.',
)
