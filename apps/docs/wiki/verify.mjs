// Verify the artifact shipped by both official and self-hosted images.
import assert from 'node:assert/strict'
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

console.log(
  'Verified ' +
    files.length +
    ' linked wiki pages and ' +
    catalog.length +
    ' catalog entries.',
)
