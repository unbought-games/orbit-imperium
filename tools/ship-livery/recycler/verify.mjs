// The goldens are decoded RGBA hashes from the four owner-reviewed study renders.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFile } from 'node:fs/promises'
import { loadRecycler, exampleEmblem, study } from './render.mjs'
import { loadPackage } from '../../ship-appearance/assets.mjs'
import { renderShipPixels } from '../../../packages/ship-appearance/index.mjs'
import { renderRecycler } from './compose.mjs'

const expected = {
  empty: '1f2b19e5db878bc16388e117325ccd51aef5afbac20994f68e936d8dc1d9352c',
  'small-cargo':
    '1f559c7031b42869d982026b41fcdad9378065757b84767fb7c95d0aa343750b',
  'light-fighter':
    '51553221666ea16eead4a4d516a21903bf3ecf9c2f0cc237b1410e52024facfe',
  'heavy-fighter':
    'f2ad4c164299e31362578a1cb2d55ed374896b631c494b9f6e82e90dd137a5ee',
}
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex')
const { asset, plates } = await loadRecycler()
const { width } = asset.manifest
const mark = await exampleEmblem()
const render = (recipe) =>
  Buffer.from(renderRecycler(asset, plates, recipe, mark))
const stock = render({})
assert.equal(
  hash(await readFile(new URL('master.png', study))),
  asset.manifest.maps.source.sha256,
)
assert.deepEqual(
  Object.keys(expected).sort(),
  ['empty', ...Object.keys(plates)].sort(),
)
assert.ok(stock.equals(Buffer.from(asset.source)))
const hull = render({ primary: '#eeeaea' }),
  accents = render({ accent: '#22cf94' })
const marked = render({ emblem: true })
const at = (x, y) =>
  4 * (Math.round((y * width) / 800) * width + Math.round((x * width) / 800))
function pixel(buf, x, y) {
  return [...buf.subarray(at(x, y), at(x, y) + 4)]
}
assert.notDeepEqual(pixel(stock, 548, 286), pixel(hull, 548, 286))
assert.deepEqual(pixel(stock, 548, 286), pixel(accents, 548, 286))
for (const [x, y] of [
  [471, 283],
  [643, 195],
  [551, 53],
  [420, 84],
]) {
  const [r, g] = pixel(accents, x, y)
  assert.ok(g - r > 50, 'Green accent must replace orange on each panel')
  assert.deepEqual(pixel(hull, x, y), pixel(stock, x, y))
}
for (const [x, y] of [
  [618, 67],
  [186, 210],
  [511, 100],
  [389, 86],
  [520, 128],
  [714, 163],
  [274, 365],
  [118, 230],
]) {
  assert.deepEqual(pixel(hull, x, y), pixel(stock, x, y))
  assert.deepEqual(pixel(accents, x, y), pixel(stock, x, y))
}
let markedPixels = 0
for (let p = 0; p < stock.length; p += 4) {
  assert.equal(hull[p + 3], stock[p + 3])
  assert.equal(accents[p + 3], stock[p + 3])
  if (hull.readUInt32BE(p) !== stock.readUInt32BE(p))
    assert.ok(asset.material[p] && !asset.material[p + 1])
  if (accents.readUInt32BE(p) !== stock.readUInt32BE(p))
    assert.ok(asset.material[p + 1] && !asset.material[p])
  if (marked.readUInt32BE(p) !== stock.readUInt32BE(p)) {
    const x = (((p / 4) % width) * 800) / width,
      y = (Math.floor(p / 4 / width) * 800) / width
    assert.ok(
      x >= 529 && x <= 616 && y >= 225 && y <= 320,
      'Mark must belong to outer hull plate',
    )
    markedPixels++
  }
}
assert.ok(markedPixels > 1000)
for (const [load, golden] of Object.entries(expected)) {
  const loaded = render({ load })
  assert.equal(
    hash(loaded),
    golden,
    load + ' moved, changed alpha, or lost its contact shadow',
  )
  const painted = render({ load, primary: '#15151b', accent: '#20cbc1' }),
    withEmblem = render({ load, emblem: true })
  const installed =
    load === 'empty'
      ? asset
      : await loadPackage('orbit-base-recycler-' + load, 'v1')
  assert.equal(installed.manifest.target.id, 'Recycler')
  const installedStock = renderShipPixels(installed, {
    primary: asset.manifest.reference[0],
    accent: asset.manifest.reference[1],
  })
  assert.equal(
    hash(installedStock),
    golden,
    'Installed Hangar source differs from approved ' + load,
  )
  const installedPaint = Buffer.from(
    renderShipPixels(installed, { primary: '#15151b', accent: '#20cbc1' }),
  )
  let donorPixels = 0
  for (let p = 0; p < stock.length; p += 4) {
    assert.equal(painted[p + 3], loaded[p + 3])
    if (!stock[p + 3] && loaded[p + 3] > 150) {
      assert.equal(
        painted.readUInt32BE(p),
        loaded.readUInt32BE(p),
        'Wreck repainted',
      )
      assert.equal(
        installedPaint.readUInt32BE(p),
        loaded.readUInt32BE(p),
        'Installed skin dyed the donor',
      )
      donorPixels++
    }
    assert.equal(
      withEmblem.readUInt32BE(p) !== loaded.readUInt32BE(p),
      marked.readUInt32BE(p) !== stock.readUInt32BE(p),
    )
  }
  if (load !== 'empty') assert.ok(donorPixels > 10000)
}
const saved = await readFile(new URL('example-recipe.json', study), 'utf8')
const before = render(JSON.parse(saved))
render({ load: 'light-fighter', primary: '#ffeedd', accent: '#ffeedd' })
assert.ok(render(JSON.parse(saved)).equals(before))
assert.ok(render({}).equals(stock))
assert.throws(() => render({ load: 'unregistered' }), /debris load/)
assert.throws(() => render({ v: 2 }), /version/)
console.log(
  'All four approved RGBA frames match. Verified dyes, fixed materials, cargo ownership, hull marking, and restored recipe.',
)
