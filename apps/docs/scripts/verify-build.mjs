// Both people and command-line clients must be able to follow the published site.
import assert from 'node:assert/strict'
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { extname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const site = fileURLToPath(new URL('../../web/dist/docs/', import.meta.url))
const source = fileURLToPath(new URL('../content/', import.meta.url))
const read = (path) => readFileSync(join(site, path), 'utf8')
const index = read('llms.txt')
const full = read('llms-full.txt')
const search = JSON.parse(read('api/search.json'))

for (const file of readdirSync(source, { recursive: true })) {
  if (!file.endsWith('.mdx')) continue
  const slug = file.slice(0, -4).replace(/(^|\/)index$/, '')
  const directory = slug.replace(/\/$/, '')
  const markdown = (directory || 'index') + '.md'
  const page = read(join(directory, 'index.html'))
  const text = read(markdown)
  assert.ok(text.startsWith('# '), markdown)
  assert.ok(
    index.includes('(/docs/' + markdown + ')'),
    'Missing from llms.txt: ' + markdown,
  )
  assert.ok(
    full.includes(text.trim()),
    'Missing from llms-full.txt: ' + markdown,
  )
  assert.match(page, /<h1\b/, file + ' has no prerendered heading')
  for (const [, target] of page.matchAll(/href="\/docs\/([^"#?]*)/g)) {
    const asset = extname(target) ? target : join(target, 'index.html')
    assert.ok(
      existsSync(join(site, asset)),
      file + ' links to missing /docs/' + target,
    )
  }
}
assert.ok(
  JSON.stringify(search).includes('Espionage'),
  'Report filters missing from the search index',
)
assert.ok(
  read('reference/player/reports/index.html').includes('next_cursor'),
  'Report fields missing in static HTML',
)
assert.ok(
  read('reference/player/reports.md').includes('next_cursor'),
  'Report fields missing in Markdown',
)
