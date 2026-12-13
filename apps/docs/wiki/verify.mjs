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
    const [dest, hash] = target.split('#')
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
console.log(
  'Verified ' +
    files.length +
    ' linked wiki pages and ' +
    catalog.length +
    ' catalog entries.',
)
