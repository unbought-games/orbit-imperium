import assert from 'node:assert/strict'
import test from 'node:test'
import { matchTitles, normalize } from '../wiki/src/search-model.mjs'

const index = [
  ['/hold', 'Allied defense', ['ACS defense']],
  ['/acs', 'Alliance Combat System', ['ACS']],
  ['/cargo', 'Large Cargo', ['LC', 'freighter']],
  ['/deployment', 'Deploy', []],
]
test('exact ship and mission shorthand wins over partial matches, even without full text search', () => {
  assert.deepEqual(
    matchTitles(index, normalize(' ACS ')).titles.map(([url]) => url),
    ['/acs', '/hold'],
  )
  assert.equal(matchTitles(index, 'acs defense').expanded, 'allied defense')
  assert.deepEqual(matchTitles(index, 'lc').titles, [['/cargo', 'Large Cargo']])
  assert.deepEqual(matchTitles(index, 'car').titles, [
    ['/cargo', 'Large Cargo'],
  ])
  assert.deepEqual(matchTitles(index, 'argo').titles, [])
})
test('full text searches retain the section query when expanding a ship alias', () => {
  for (const term of ['LC deploy', 'freighter deploy', 'Large Cargo deploy']) {
    assert.equal(
      matchTitles(index, normalize(term)).expanded,
      'large cargo deploy',
    )
  }
})
