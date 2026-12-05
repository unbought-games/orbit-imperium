// Offline checks against the approved master and named surfaces on the painting.
import assert from 'node:assert/strict'
import sharp from 'sharp'
import { fileURLToPath } from 'node:url'
import { loadPackage } from '../../ship-appearance/assets.mjs'
import { mount, renderFreighter } from './compose.mjs'

const bay = new URL(
  '../../../art/orbit-base/ships/v1/large-cargo-freighter/forward-bay/',
  import.meta.url,
)
const pixels = async (url) => sharp(url.pathname).ensureAlpha().raw().toBuffer()
const asset = await loadPackage(
  'orbit-base-large-cargo',
  'v1',
  fileURLToPath(new URL('../', bay)),
)
const plates = {}
for (const load of ['empty', 'cable-reel']) {
  plates[load] = {
    source: await pixels(new URL('plates/' + load + '.png', bay)),
    material: await pixels(new URL('plates/' + load + '-materials.png', bay)),
  }
}
const defaults = { primary: '#146b76', accent: '#df9223', emblem: false }
const texture = {
  width: 1,
  height: 1,
  pixels: new Uint8ClampedArray([20, 30, 40, 255]),
}
const render = (load, changes = {}) =>
  renderFreighter(asset, plates, texture, { ...defaults, load, ...changes })
const reference = await pixels(new URL('../master.png', bay))
const stock = render('container')
assert.deepEqual(Buffer.from(stock), reference)
const { width } = asset.manifest
function sample(img, x, y) {
  const i = 4 * (y * width + x)
  return Array.from(img.subarray(i, i + 4))
}
for (const load of ['container', 'empty', 'cable-reel']) {
  const art = render(load),
    hull = render(load, { primary: '#d01f80' }),
    freight = render(load, { accent: '#5feaba' }),
    marked = render(load, { emblem: true })
  function unchanged(a, b, x, y) {
    assert.deepEqual(
      sample(a, x, y),
      sample(b, x, y),
      load + ' at ' + x + ',' + y,
    )
  }
  function changed(a, b, x, y) {
    assert.notDeepEqual(
      sample(a, x, y),
      sample(b, x, y),
      load + ' at ' + x + ',' + y,
    )
  }
  changed(art, hull, 240, 770)
  unchanged(art, freight, 240, 770)
  changed(art, freight, 800, 550)
  unchanged(art, hull, 800, 550)
  for (const [x, y] of [
    [150, 843],
    [1268, 165],
  ]) {
    unchanged(art, hull, x, y)
    unchanged(art, freight, x, y)
  }
  changed(art, marked, 992, 524)
  if (load === 'container') changed(art, marked, 578, 654)
  else {
    unchanged(art, marked, 578, 654)
    changed(art, freight, 580, 523) // Door immediately above the copper winding
    if (load === 'cable-reel') {
      for (const [x, y] of [
        [500, 590],
        [691, 639],
        [532, 711],
      ]) {
        unchanged(art, hull, x, y)
        unchanged(art, freight, x, y)
      }
    }
    const layer = plates[load].source
    let changedPixels = 0
    for (let i = 0; i < art.length; i += 4) {
      const x = ((i / 4) % width) - mount.x,
        y = Math.floor(i / 4 / width) - mount.y
      assert.equal(art[i + 3], stock[i + 3])
      if (
        art[i] === stock[i] &&
        art[i + 1] === stock[i + 1] &&
        art[i + 2] === stock[i + 2]
      )
        continue
      assert.ok(
        x >= 0 &&
          x < mount.width &&
          y >= 0 &&
          y < mount.height &&
          layer[4 * (y * mount.width + x) + 3] > 0,
        'Change outside mount',
      )
      changedPixels++
    }
    console.log(
      load + ': ' + changedPixels + ' changed pixels within the mount',
    )
  }
}
console.log(
  'Exact stock RGBA, protected materials, independent dyes, emblem ownership and mount boundaries passed.',
)

const {
  bayIds,
  loadNames,
  readRecipe,
  recipeFragment,
  regions,
  prepareSprites,
  renderBays,
} = await import('./bays.mjs')
const layerDir = new URL('../cargo-bays/plates/', bay)
const layer = (name) => pixels(new URL(name + '.png', layerDir))
const kit = { masks: {}, footprint: await layer('footprint') }
for (const id of bayIds) kit.masks[id] = await layer(id + '-mask')
for (const id of ['aft-far', 'aft-near', 'deck'])
  kit[id] = {
    source: await layer(id),
    material: await layer(id + '-materials'),
  }
kit.stamps = prepareSprites({
  'cable-reel': await layer('cable-reel'),
  greenhouse: await layer('greenhouse'),
})
const all = (load) => Object.fromEntries(bayIds.map((id) => [id, load]))
const scene = (loads, options = {}) =>
  renderBays(asset, plates, kit, texture, { ...defaults, loads, ...options })
const options = Object.keys(loadNames)
for (let index = 0; index < options.length ** bayIds.length; index++) {
  const loads = Object.fromEntries(
    bayIds.map((id, pos) => [
      id,
      options[Math.floor(index / options.length ** pos) % options.length],
    ]),
  )
  assert.deepEqual(
    readRecipe(recipeFragment({ ...defaults, loads })).loads,
    loads,
  )
}
assert.deepEqual(readRecipe('#v=2&mid-near=bad&aft-near=greenhouse').loads, {
  ...all('container'),
  'aft-near': 'greenhouse',
})
for (const forward of ['container', 'empty', 'cable-reel']) {
  const legacy = readRecipe(
    '#v=1&load=' + forward + '&primary=%23c23571&emblem=true',
  )
  assert.deepEqual(legacy.loads, { ...all('container'), forward })
  assert.deepEqual(
    scene(legacy.loads, legacy),
    render(forward, { primary: '#c23571', emblem: true }),
  )
}
const empty = scene(all('empty'))
assert.deepEqual(scene(all('container')), stock)
for (const [x, y] of [
  [527, 512],
  [790, 559],
  [664, 550],
  [880, 405],
]) {
  const deckIndex =
    4 * ((y - regions.rear.y) * regions.rear.width + x - regions.rear.x)
  assert.deepEqual(
    sample(empty, x, y),
    Array.from(kit.deck.source.subarray(deckIndex, deckIndex + 4)),
    'Unobstructed steel at ' + x + ',' + y,
  )
}
// Each station can be the only installed load. In the center of each occupied
// mount the rendered art must change, in all four states, independently.
const seats = {
  forward: [469, 694],
  'mid-far': [638, 474],
  'mid-near': [902, 530],
  'aft-far': [906, 330],
  'aft-near': [1133, 378],
}
for (const id of bayIds) {
  const observed = new Set()
  for (const load of options) {
    const art = scene({ ...all('empty'), [id]: load })
    observed.add(sample(art, ...seats[id]).join(','))
    for (const other of bayIds.filter((other) => other !== id))
      assert.deepEqual(
        sample(art, ...seats[other]),
        sample(empty, ...seats[other]),
        'Neighbor changed: ' + other,
      )
  }
  assert.equal(observed.size, 4, 'Indistinguishable load at ' + id)
}
const markedScene = {
  ...all('greenhouse'),
  forward: 'container',
  'mid-near': 'container',
}
for (const id of ['forward', 'mid-near']) {
  const [x, y] = id === 'forward' ? [578, 654] : [992, 524]
  for (const load of options) {
    const loads = { ...markedScene, [id]: load }
    const plain = scene(loads),
      marked = scene(loads, { emblem: true })
    const same = sample(plain, x, y).join() === sample(marked, x, y).join()
    assert.equal(same, load !== 'container', 'Receiver ownership at ' + id)
  }
}
console.log(
  'All 1,024 recipe combinations round-trip; independent mounts, deck reveals, legacy renders and visible emblem receivers passed.',
)
