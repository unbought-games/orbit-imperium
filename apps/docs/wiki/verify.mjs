// Verify the artifact shipped by both official and self-hosted images.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import sharp from 'sharp'
import { existsSync, readFileSync, readdirSync, cpSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
const root = fileURLToPath(new URL('../../web/dist/wiki/', import.meta.url))
const html = (slug) => readFileSync(join(root, slug, 'index.html'), 'utf8')
const files = readdirSync(root, { recursive: true }).filter((f) =>
  f.endsWith('index.html'),
)
const visited = new Set()
function visit(file) {
  if (visited.has(file)) return
  visited.add(file)
  const page = readFileSync(join(root, file), 'utf8')
  assert.match(page, /<h1\b/, file)
  assert.doesNotMatch(page, /\b(?:undefined|NaN)\b/, file)
  for (const [, target] of page.matchAll(/(?:href|src)="([^"]+)"/g)) {
    const [dest, hash] = target.split(/[?#]/)
    if (!dest && hash)
      assert.ok(page.includes('id="' + hash + '"'), file + ' missing ' + target)
    if (dest.startsWith('/art/'))
      assert.ok(
        existsSync(new URL('../../web/public' + dest, import.meta.url)),
        file + ' missing ' + dest,
      )
    if (!dest.startsWith('/wiki/')) continue
    const path = dest.slice(6) + (dest.endsWith('/') ? 'index.html' : '')
    assert.ok(existsSync(join(root, path)), file + ' missing ' + dest)
    if (path.endsWith('index.html')) visit(path)
  }
}
visit('index.html')
assert.deepEqual(
  files.filter((f) => !visited.has(f)),
  [],
  'Unreachable wiki pages',
)
const catalog = JSON.parse(
  readFileSync(new URL('catalog.json', import.meta.url)),
)
for (const {
  entry: { key },
} of catalog) {
  const name = key.id.replace(/([a-z])([A-Z])/g, '$1 $2')
  assert.equal(
    files.filter((f) =>
      f.endsWith('/' + name.toLowerCase().replaceAll(' ', '-') + '/index.html'),
    ).length,
    1,
    name,
  )
}
const achievements = JSON.parse(
  readFileSync(
    new URL('../../../rules/content/achievements.json', import.meta.url),
  ),
)
for (const award of achievements) {
  const slug = 'achievements/' + award.id
  assert.equal(
    visited.has(slug + '/index.html'),
    !award.traits.includes('hidden'),
    slug,
  )
  if (award.traits.includes('hidden'))
    assert.ok(!html('').includes('/wiki/' + slug + '/'))
}
assert.match(html('ships/large-cargo'), /<dd>25,000<\/dd>/)
assert.match(html('ships/large-cargo'), /after fuel/)
assert.match(
  html('ships/large-cargo'),
  /Base fuel use<\/dt>[^]*?data-resource="deuterium"/,
)
const home = html('')
const header = home.match(/<header\b[^>]*>(.*?)<\/header>/s)?.[1] ?? ''
assert.match(
  header,
  /<a\b[^>]*aria-label="Join Discord"[^>]*>.*?<button\b[^>]*aria-label="Search the wiki"/s,
  'Wiki header must offer Join Discord before Search the wiki',
)
assert.match(
  home,
  /href="\/wiki\/achievements\/"><img[^>]*><h3>Achievements<\/h3>/,
)
assert.doesNotMatch(home, /<h3>\s*<\/h3>/)
for (const section of ['ships', 'buildings', 'achievements']) {
  assert.ok(
    home.includes('&quot;/wiki/' + section + '/&quot;'),
    section + ' missing from title search',
  )
}
assert.match(
  html('getting-started/logging-off'),
  /href="\/wiki\/guides\/fleet-saving\/"/,
)
assert.match(html('mechanics/acs'), /Create attack group/)
assert.ok(existsSync(join(root, 'pagefind/pagefind.js')))
assert.ok(readdirSync(join(root, 'pagefind/fragment')).length >= files.length)
cpSync(
  new URL('../node_modules/pagefind/LICENSE', import.meta.url),
  join(root, 'pagefind/LICENSE'),
  { recursive: true },
)
for (const { entry } of catalog) {
  const { kind, id } = entry.key
  if (!['Ship', 'Defense'].includes(kind)) continue
  const section = kind === 'Ship' ? 'ships' : 'defenses'
  const slug = id.replace(/([a-z])([A-Z])/g, '$1-$2').toLowerCase()
  const page = html(section + '/' + slug)
  assert.ok(
    page.includes('href="/wiki/' + section + '/compare/?units=' + id + ','),
    id,
  )
  assert.ok(page.includes('id="rapid-fire"'), id)
}
assert.match(html('ships/battlecruiser'), /85\.71%/)
// React inserts comment nodes between static and dynamic text.
const comparisonHtml = (section) =>
  html(section + '/compare').replaceAll('<!-- -->', '')
for (const section of ['ships', 'defenses']) {
  const page = comparisonHtml(section)
  const guard = page.indexOf('if (location.search)')
  const pending = page.indexOf('data-plan-pending=')
  assert.match(
    page.slice(0, pending),
    /addEventListener\(\s*['"]astro:hydration-error['"]/,
  )
  assert.match(page, /wiki\.comparison\.hydration/)
  assert.ok(
    guard >= 0 && guard < pending && pending < page.indexOf('<table'),
    section + ' must gate the prerendered table before paint',
  )
}
assert.match(comparisonHtml('ships'), /<span>Rapid fire against<\/span>/)
assert.match(comparisonHtml('defenses'), /Recovery after combat/)

// Check the actual prerendered head, not a second list of expected routes.
const titles = new Set()
const images = new Set()
const pages = readFileSync(join(root, 'pages.txt'), 'utf8').trim().split('\n')
assert.deepEqual(
  pages.sort(),
  files.map((f) => '/wiki/' + f.slice(0, -'index.html'.length)).sort(),
)
const missing = readFileSync(join(root, '404.html'), 'utf8')
assert.match(missing, /name="robots" content="noindex"/)
assert.doesNotMatch(missing, /rel="canonical"|property="og:image"/)
for (const route of pages) {
  const slug = route.slice(6)
  const head = html(slug).split('</head>')[0]
  const canonical = '__ORBIT_ORIGIN__' + route
  const meta = (name) => {
    const values = [
      ...head.matchAll(/<meta (?:name|property)="([^"]+)" content="([^"]+)"/g),
    ].filter(([, key]) => key === name)
    assert.equal(values.length, 1, route + ' needs one ' + name)
    return values[0][2]
  }
  assert.equal(head.match(/rel="canonical"/g)?.length, 1, route)
  assert.ok(head.includes('rel="canonical" href="' + canonical + '"'), route)
  assert.match(meta('robots'), /^index, follow, max-image-preview:large$/)
  assert.equal(meta('og:url'), canonical)
  const title = head.match(/<title>([^<]+)<\/title>/)[1]
  assert.ok(!titles.has(title), title)
  titles.add(title)
  assert.equal(meta('og:title'), title)
  assert.equal(meta('twitter:title'), title)
  assert.equal(meta('twitter:card'), 'summary_large_image')
  assert.equal(meta('og:description'), meta('description'))
  assert.equal(meta('twitter:description'), meta('description'))
  const bytes = readFileSync(join(root, slug, 'preview.jpg'))
  const hash = createHash('sha256').update(bytes).digest('hex').slice(0, 12)
  assert.ok(!images.has(hash), 'Duplicate preview on ' + route)
  images.add(hash)
  const image = await sharp(bytes).metadata()
  assert.equal(image.format, 'jpeg')
  assert.equal(image.width, 1200)
  assert.equal(image.height, 630)
  assert.equal(meta('og:image:type'), 'image/jpeg')
  assert.equal(meta('og:image:width'), String(image.width))
  assert.equal(meta('og:image:height'), String(image.height))
  assert.equal(meta('og:image'), canonical + 'preview.jpg?v=' + hash)
  assert.equal(meta('twitter:image'), meta('og:image'))
  assert.equal(meta('twitter:image:alt'), meta('og:image:alt'))
  const data = JSON.parse(
    head.match(/<script type="application\/ld\+json">(.*?)<\/script>/)[1],
  )
  assert.equal(data.url, '__ORBIT_ORIGIN_JSON__' + route)
  assert.equal(data.image[0], data.url + 'preview.jpg?v=' + hash)
  if (slug) {
    const trail = data.breadcrumb.itemListElement
    assert.equal(trail.at(-1).item, data.url)
    assert.equal(trail[0].item, '__ORBIT_ORIGIN_JSON__/wiki/')
    if (slug.split('/').length > 2) {
      assert.equal(
        trail[1].item,
        '__ORBIT_ORIGIN_JSON__/wiki/' + slug.split('/')[0] + '/',
      )
    }
  }
}
assert.match(
  html('ships/recycler'),
  /name="description" content="Recycler costs 10,000 metal, 6,000 crystal, and 2,000 deuterium\./,
)

console.log(
  'Verified ' +
    files.length +
    ' linked wiki pages with share cards and ' +
    catalog.length +
    ' catalog entries.',
)
