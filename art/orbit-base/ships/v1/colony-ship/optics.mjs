// Fixed camera glass and lighting from the six-habitat study. Used only at build time.
const clamp = (a) => Math.min(Math.max(a, 0), 1)
const smooth = (a, b, t) => {
  const u = clamp((t - a) / (b - a))
  return u * u * (3 - 2 * u)
}
const fade = (a, b, t) => 1 - smooth(a, b, t)
const rgb = (a, b, k) => a + (b - a) * clamp(k)
function sample(p, u, v, c) {
  const { width: w, height: h } = p.info
  const x = clamp(u) * (w - 1.01),
    y = clamp(v) * (h - 1.01),
    i = 3 * (Math.floor(y) * w + Math.floor(x))
  const s = (k) => rgb(p.data[k + c], p.data[k + c + 3], x % 1)
  return rgb(s(i), s(i + w * 3), y % 1)
}
export const mount = { x: 570, y: 140, width: 600, height: 600 }
export function developPlate(base, stride, mask, shade, gloss, texture, id) {
  const plate = Buffer.alloc(mask.length)
  for (let y = mount.y; y < mount.y + mount.height; y++)
    for (let x = mount.x; x < mount.x + mount.width; x++) {
      const i = ((y - mount.y) * mount.width + x - mount.x) * 4 + 3
      const cover = mask[i] / 255
      if (!cover) continue
      const j = (stride * y + x) * 4
      plate[i] = 255
      const dx = (x - 868) / 284,
        dy = (y - 436) / 284
      const r = Math.min(1, Math.hypot(dx, dy))
      // Bend the edge of the diorama beneath the curved glass.
      const f =
        0.5 *
        (0.66 + (0.34 * Math.asin(r)) / (Math.PI * 0.5 * Math.max(r, 1e-6)))
      const u = 0.5 + dx * f
      const v0 = 0.5 + dy * f
      const v = id === 'ember-isles' ? v0 - 0.095 * Math.sin(v0 * Math.PI) : v0
      const dark =
        1 -
        0.54 * (1 - shade[i] / 255) -
        0.59 * smooth(0.55, 0.92, dy) -
        0.2 * smooth(0.77, 1, r)
      const sky = 0.35 * fade(-0.97, -0.53, dy)
      const fresnel = 0.34 * smooth(0.8, 1, r)
      const rim = Math.hypot(dx, (y - 397) / 286)
      const gleam =
        (0.27 * Math.exp(-((rim - 0.887) ** 2) / 0.00055) +
          0.15 * Math.exp(-((rim - 0.96) ** 2) / 0.00045)) *
        smooth(0.3, 0.73, dy)
      const highlight = gloss[i] / 255
      const edge =
        0.53 *
        Math.exp(-((r - 0.966) ** 2) / 0.00012) *
        fade(-0.97, -0.84, dy) *
        smooth(-0.18, 0.08, dx)
      for (let c = 0; c < 3; c++) {
        let a = sample(texture, u, v, c) * dark
        a = rgb(a, [147, 186, 222][c], sky)
        a = rgb(a, [160, 184, 202][c], fresnel)
        a = rgb(a, [240, 246, 255][c], gleam + highlight + edge)
        // Overlapping shadows can drive the signed lighting term below zero.
        // Clip after reflections and coverage so the Buffer cannot wrap it.
        const value = Math.round(rgb(base[j + c], a, cover))
        plate[i - 3 + c] = Math.max(0, Math.min(255, value))
      }
    }
  return plate
}
