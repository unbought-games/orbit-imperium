import { renderFinish } from '../../../packages/ship-appearance/finish.mjs'
import { renderFreighter } from './compose.mjs'
import regions from '../../../art/orbit-base/ships/v1/large-cargo-freighter/cargo-bays/plates/layout.json' with { type: 'json' }

export const bayIds = ['forward', 'mid-far', 'mid-near', 'aft-far', 'aft-near']
export const loadNames = {
  container: 'Container',
  empty: 'Empty deck',
  'cable-reel': 'Cable reel',
  greenhouse: 'Greenhouse',
}
const drawingOrder = ['aft-far', 'aft-near', 'mid-far', 'mid-near', 'forward']
// Floor centers and local scale in the fixed ship view.
const seats = {
  'mid-far': [638, 474, 0.7, 0.91],
  'mid-near': [902, 530, 0.72, 0.94],
  'aft-far': [906, 330, 0.61, 0.78],
  'aft-near': [1133, 378, 0.62, 0.8],
}
export { regions }

export function readRecipe(fragment) {
  const q = new URLSearchParams(fragment.replace(/^#/, ''))
  const known = q.get('v') === '1' || q.get('v') === '2'
  const loads = {}
  for (const id of bayIds) {
    let choice
    if (q.get('v') === '2') choice = q.get(id)
    if (q.get('v') === '1' && id === 'forward') choice = q.get('load')
    loads[id] = Object.hasOwn(loadNames, choice) ? choice : 'container'
  }
  const color = (key, fallback) =>
    known && /^#[0-9a-f]{6}$/i.test(q.get(key)) ? q.get(key) : fallback
  return {
    v: 2,
    loads,
    primary: color('primary', '#146b76'),
    accent: color('accent', '#df9223'),
    emblem: known && q.get('emblem') === 'true',
  }
}
export function recipeFragment({ loads, primary, accent, emblem }) {
  return new URLSearchParams({
    v: 2,
    ...loads,
    primary,
    accent,
    emblem,
  }).toString()
}
function visit(rect, fn) {
  for (let row = 0; row < rect.height; row++)
    for (let col = 0; col < rect.width; col++)
      fn(rect.x + col, rect.y + row, 4 * (row * rect.width + col))
}
function mix(dst, i, src, j, weight) {
  if (weight === 0) return
  for (let c = 0; c < 4; c++) dst[i + c] += weight * (src[j + c] - dst[i + c])
}
function patchColors(art, recipe, reference, rect) {
  return renderFinish(
    art.source,
    art.material,
    { colors: [recipe.primary, recipe.accent] },
    { ...rect, reference },
  )
}
function stamp(result, width, changed, sprite, rect) {
  visit(rect, (x, y, i) => {
    const a = sprite[i + 3] / 255
    if (!a) return
    const p = y * width + x,
      j = p * 4,
      b = (result[j + 3] / 255) * (1 - a),
      total = a + b
    changed[p] = 1
    for (let c = 0; c < 3; c++)
      result[j + c] = (sprite[i + c] * a + result[j + c] * b) / total
    result[j + 3] = total * 255
  })
}

// Resample each transferable photographed load once at the appropriate seat.
// Premultiplied filtering keeps antialiases clean on transparent silhouettes.
export function prepareSprites(images) {
  const stamps = {}
  for (const id of drawingOrder) {
    stamps[id] = {}
    for (const [name, src] of Object.entries(images)) {
      const original = regions.sprites[name],
        reel = name === 'cable-reel'
      const [ax, ay] = reel ? [516, 684] : [465, 694]
      const [cx, cy, rs, gs] = seats[id] ?? [ax, ay, 1, 1]
      const s = reel ? rs : gs
      const rect = {
        x: Math.round(cx + (original.x - ax) * s),
        y: Math.round(cy + (original.y - ay) * s),
        width: Math.round(original.width * s),
        height: Math.round(original.height * s),
      }
      if (s === 1) {
        stamps[id][name] = { rect, pixels: src }
        continue
      }
      const pixels = new Uint8ClampedArray(rect.width * rect.height * 4)
      visit(rect, (x, y, i) => {
        const u = ((x - rect.x + 0.5) * original.width) / rect.width - 0.5,
          v = ((y - rect.y + 0.5) * original.height) / rect.height - 0.5
        const left = Math.floor(u),
          top = Math.floor(v)
        let a = 0,
          r = 0,
          g = 0,
          b = 0
        for (let dy = 0; dy < 2; dy++)
          for (let dx = 0; dx < 2; dx++) {
            const ox = left + dx,
              oy = top + dy
            if (
              ox < 0 ||
              oy < 0 ||
              ox >= original.width ||
              oy >= original.height
            )
              continue
            const j = 4 * (oy * original.width + ox)
            const t =
              (1 - Math.abs(u - ox)) * (1 - Math.abs(v - oy)) * src[j + 3]
            a += t
            r += t * src[j]
            g += t * src[j + 1]
            b += t * src[j + 2]
          }
        if (a) {
          pixels[i] = r / a
          pixels[i + 1] = g / a
          pixels[i + 2] = b / a
          pixels[i + 3] = a
        }
      })
      stamps[id][name] = { rect, pixels }
    }
  }
  return stamps
}
export function renderBays(asset, forwardPlates, kit, texture, recipe) {
  const { loads } = recipe,
    width = asset.manifest.width
  const front = loads.forward
  const initial = renderFreighter(asset, forwardPlates, texture, {
    ...recipe,
    load: front === 'greenhouse' ? 'empty' : front,
  })
  const rearChanges = bayIds.slice(1).filter((id) => loads[id] !== 'container')
  if (!rearChanges.length && front !== 'greenhouse') return initial
  const dst = new Uint8ClampedArray(initial),
    changed = new Uint8Array(dst.length / 4)
  if (rearChanges.length) {
    const deck = patchColors(
      kit.deck,
      recipe,
      asset.manifest.reference,
      regions.rear,
    )

    const openFront =
      front === 'empty' || front === 'greenhouse'
        ? initial
        : renderFreighter(asset, forwardPlates, texture, {
            ...recipe,
            load: 'empty',
          })
    const affected = new Uint8Array(dst.length / 4)
    for (const id of rearChanges)
      visit(regions.bays[id], (x, y, i) => {
        const p = y * width + x
        affected[p] = Math.max(affected[p], kit.masks[id][i + 1])
      })
    // An aft door was painted in full from a different exposure. When an
    // adjacent load uncovers it, keep the whole face on that exposure so a
    // legacy rail fitting cannot reappear halfway up the door.
    const newlyExposedAft = ['aft-far', 'aft-near'].filter((id) => {
      if (loads[id] !== 'container') return false
      let overlaps = false
      visit(regions.bays[id], (x, y, i) => {
        if (kit.masks[id][i] && affected[y * width + x]) overlaps = true
      })
      return overlaps
    })
    for (const id of newlyExposedAft)
      visit(regions.bays[id], (x, y, i) => {
        const p = y * width + x
        affected[p] = Math.max(affected[p], kit.masks[id][i])
      })
    visit(regions.rear, (x, y, i) => {
      const w = kit.footprint[i] / 255
      if (!w) return
      const p = y * width + x
      changed[p] = 1
      mix(dst, 4 * p, deck, i, w)
    })
    for (const id of drawingOrder) {
      const load = loads[id]
      if (load === 'empty') continue
      if (load === 'container') {
        const restored =
          kit[id] &&
          patchColors(
            kit[id],
            recipe,
            asset.manifest.reference,
            regions.bays[id],
          )
        const src = restored ?? (id === 'forward' ? initial : openFront)
        visit(regions.bays[id], (x, y, i) => {
          const p = y * width + x
          if (!changed[p]) return
          const w = kit.masks[id][i] / 255
          if (!w) return
          mix(dst, 4 * p, src, restored ? i : 4 * p, w)
        })
      } else {
        const { rect, pixels } = kit.stamps[id][load]
        stamp(dst, width, changed, pixels, rect)
        visit(rect, (x, y, i) => {
          if (pixels[i + 3]) affected[y * width + x] = 255
        })
      }
    }
    // Preserve the exact legacy paint and hardware on unaffected stations.
    for (let p = 0; p < changed.length; p++) {
      if (changed[p] && affected[p] < 255)
        mix(dst, 4 * p, initial, 4 * p, 1 - affected[p] / 255)
    }
  } else {
    const { rect, pixels } = kit.stamps.forward.greenhouse
    stamp(dst, width, changed, pixels, rect)
  }
  return dst
}
