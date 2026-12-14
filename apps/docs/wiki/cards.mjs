// Build the card from the same title, breadcrumb and artwork as the page.
// Render offline with a bundled serif and the wiki's existing atlas and crest.
import { createHash } from 'node:crypto'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import sharp from 'sharp'
import { measure, render } from 'takumi-js'

const root = fileURLToPath(new URL('../../web/dist/wiki/', import.meta.url))
const asset = (path) => new URL('../../web/public' + path, import.meta.url)
const fonts = [
  {
    name: 'Editorial',
    data: readFileSync(
      new URL(
        '../node_modules/@fontsource/source-serif-4/files/source-serif-4-latin-600-normal.woff2',
        import.meta.url,
      ),
    ),
  },
]

const orbits =
  Buffer.from(`<svg width="1200" height="630" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <radialGradient id="light" cx="75%" cy="48%" r="68%">
      <stop stop-color="#2d7095" stop-opacity=".66"/>
      <stop offset="1" stop-color="#071620" stop-opacity=".94"/>
    </radialGradient>
  </defs>
  <rect width="1200" height="630" fill="url(#light)"/>
  <g transform="translate(888 315) rotate(-24)" fill="none" stroke="#99d6ef" stroke-width="1.4">
    <ellipse rx="345" ry="171" opacity=".46"/>
    <ellipse rx="413" ry="226" opacity=".4" stroke-dasharray="4 9"/>
    <ellipse rx="490" ry="277" opacity=".22"/>
    <g fill="#c1e1ec" stroke="none">
      <circle cy="226" r="4"/><circle cy="-277" r="4"/>
    </g>
  </g>
</svg>`)
const crest = await sharp(fileURLToPath(asset('/brand-orbit-by-unbought.svg')))
  .resize(350)
  .png()
  .toBuffer()
const sky = await sharp(fileURLToPath(asset('/art/atlas/atmosphere-1600.webp')))
  .flop()
  .resize(1200, 630)
  .composite([{ input: orbits }, { input: crest, left: 66, top: 66 }])
  .png()
  .toBuffer()

async function headline(text) {
  const width = 530
  for (let fontSize = 100; fontSize >= 44; fontSize -= 4) {
    const node = {
      type: 'text',
      text,
      style: {
        fontFamily: 'Editorial',
        fontSize,
        color: '#f9ecd1',
        lineHeight: 1.07,
        letterSpacing: '-0.025em',
      },
    }
    const { height, runs } = await measure(node, { fonts, width })
    if (height > 250 || runs.some((r) => r.x + r.width > width)) continue
    // Ink can extend beyond a glyph’s measured advance, especially J and f.
    const padding = 16
    const input = await render(
      { type: 'container', style: { padding }, children: [node] },
      {
        fonts,
        width: width + 2 * padding,
        height: Math.ceil(height) + 2 * padding,
        emoji: 'from-font',
      },
    )
    return {
      input,
      left: 70 - padding,
      top: Math.round(338 - height / 2) - padding,
    }
  }
  throw Error('Wiki card title does not fit: ' + text)
}

const layers = new Map()
async function portrait(path) {
  if (!layers.has(path)) {
    const input = await sharp(fileURLToPath(asset(path)))
      .resize(580, 580)
      .png()
      .toBuffer()
    layers.set(path, { input, top: 25, left: 598 })
  }
  return layers.get(path)
}

async function card(data) {
  const crumbs = data.breadcrumb?.itemListElement
  const section = crumbs?.length === 3 ? crumbs[1].name : null
  const label = section ? 'Wiki   /   ' + section : 'Player wiki'
  const input = await render(
    {
      type: 'text',
      text: label.toUpperCase(),
      style: {
        color: '#a5deef',
        fontWeight: 600,
        fontSize: 25,
        letterSpacing: 4,
      },
    },
    { width: 560, height: 44, emoji: 'from-font' },
  )
  return sharp(sky)
    .composite([
      await portrait(data.image[1].replace('__ORBIT_ORIGIN_JSON__', '')),
      { input, top: 526, left: 73 },
      await headline(data.name),
    ])
    .jpeg({ quality: 89 })
    .toBuffer()
}

const paths = []
for (const file of readdirSync(root, { recursive: true }).sort()) {
  if (!file.endsWith('index.html')) continue
  const html = readFileSync(join(root, file), 'utf8')
  const data = JSON.parse(
    html.match(/<script type="application\/ld\+json">(.*?)<\/script>/)[1],
  )
  const image = await card(data)
  const hash = createHash('sha256').update(image).digest('hex').slice(0, 12)
  writeFileSync(join(root, dirname(file), 'preview.jpg'), image)
  writeFileSync(join(root, file), html.replaceAll('__CARD_HASH__', hash))
  paths.push('/wiki/' + file.slice(0, -'index.html'.length))
}
writeFileSync(join(root, 'pages.txt'), paths.join('\n') + '\n')
