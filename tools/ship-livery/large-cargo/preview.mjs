import { decodePackagePng } from '../../../packages/ship-appearance/png.mjs'
import { mount } from './compose.mjs'
import {
  bayIds,
  loadNames,
  prepareSprites,
  readRecipe,
  recipeFragment,
  regions,
  renderBays,
} from './bays.mjs'
const labels = {
  forward: 'Forward',
  'mid-far': 'Mid · far side',
  'mid-near': 'Mid · near side',
  'aft-far': 'Aft · far side',
  'aft-near': 'Aft · near side',
}
const footprints = {
  forward: '260,635 500,509 684,541 452,675',
  'mid-far': '442,448 673,336 825,360 618,478',
  'mid-near': '703,506 915,386 1083,419 889,539',
  'aft-far': '735,309 927,220 1071,246 880,337',
  'aft-near': '969,352 1154,260 1308,286 1130,383',
}
const form = document.querySelector('form')
const canvas = document.querySelector('canvas')
const status = document.querySelector('[role=status]')
const decode = (data, w, h) =>
  decodePackagePng(
    Uint8Array.from(atob(data), (c) => c.charCodeAt(0)),
    w,
    h,
  )
async function start() {
  const { manifest } = embedded
  const asset = { manifest }
  for (const [name, data] of Object.entries(embedded.maps))
    asset[name] = await decode(data, manifest.width, manifest.height)
  const plates = {}
  for (const [name, plate] of Object.entries(embedded.plates))
    plates[name] = {
      source: await decode(plate.source, mount.width, mount.height),
      material: await decode(plate.material, mount.width, mount.height),
    }
  const kit = { masks: {} },
    sprites = {}
  async function regionImage(bytes, rect) {
    return decode(bytes, rect.width, rect.height)
  }
  kit.footprint = await regionImage(embedded.kit.footprint, regions.rear)
  for (const id of bayIds)
    kit.masks[id] = await regionImage(embedded.kit.masks[id], regions.bays[id])
  for (const [id, rect] of Object.entries(regions.sprites))
    sprites[id] = await regionImage(embedded.kit.sprites[id], rect)
  kit.stamps = prepareSprites(sprites)
  for (const name of ['aft-far', 'aft-near', 'deck'])
    kit[name] = {
      source: await regionImage(
        embedded.kit[name].source,
        regions.bays[name] ?? regions.rear,
      ),
      material: await regionImage(
        embedded.kit[name].material,
        regions.bays[name] ?? regions.rear,
      ),
    }
  const texture = {
    width: 256,
    height: 276,
    pixels: await decode(embedded.emblem, 256, 276),
  }
  const controls = form.elements
  const outline = document.querySelector('.stage polygon')
  for (const id of bayIds) {
    const label = document.createElement('label'),
      select = document.createElement('select')
    label.append(labels[id], select)
    select.name = id
    for (const [value, name] of Object.entries(loadNames))
      select.add(new Option(name, value))
    select.onfocus = () => outline.setAttribute('points', footprints[id])
    select.onblur = () => outline.setAttribute('points', '')
    document.getElementById('bays').append(label)
  }
  function draw(recipe) {
    for (const id of bayIds) controls[id].value = recipe.loads[id]
    controls.primary.value = recipe.primary
    controls.accent.value = recipe.accent
    controls.emblem.checked = recipe.emblem
    const rgba = renderBays(asset, plates, kit, texture, recipe)
    canvas
      .getContext('2d')
      .putImageData(new ImageData(rgba, manifest.width, manifest.height), 0, 0)
    const counts = Object.values(recipe.loads)
    const summary = Object.entries({
      container: ['container', 'containers'],
      'cable-reel': ['cable reel', 'cable reels'],
      greenhouse: ['greenhouse', 'greenhouses'],
      empty: ['empty bay', 'empty bays'],
    })
      .flatMap(([id, pair]) => {
        const n = counts.filter((v) => v === id).length
        return n ? [n + ' ' + pair[Number(n !== 1)]] : []
      })
      .join(' · ')
    status.textContent = summary
    canvas.setAttribute('aria-label', 'Large Cargo, ' + summary)
  }
  const selection = () => readRecipe(location.hash)
  function update(recipe) {
    history.replaceState(null, '', '#' + recipeFragment(recipe))
    draw(recipe)
  }
  draw(selection())
  form.querySelector('fieldset').disabled = false
  form.addEventListener('change', () =>
    update({
      loads: Object.fromEntries(bayIds.map((id) => [id, controls[id].value])),
      primary: controls.primary.value,
      accent: controls.accent.value,
      emblem: controls.emblem.checked,
    }),
  )
  controls.resetPaint.addEventListener('click', () =>
    update({ ...selection(), primary: '#146b76', accent: '#df9223' }),
  )
  window.addEventListener('hashchange', () => draw(selection()))
}
start().catch((error) => {
  status.textContent =
    'The ship preview could not load. Reopen the original HTML file.'
  const details = document.querySelector('details')
  details.hidden = false
  details.querySelector('pre').textContent =
    'large-cargo.preview.load · ' + String(error)
})
