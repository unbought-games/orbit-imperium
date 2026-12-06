import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import Ajv from 'ajv'
const schema = JSON.parse(
  readFileSync(new URL('../scenarios/schema.json', import.meta.url)),
)
const check = new Ajv({ allErrors: true, strict: false }).compile(schema)
test('playground and handwritten multi-user batches conform to the published schema', () => {
  for (const document of [
    JSON.parse(
      readFileSync(new URL('../scenarios/playground.json', import.meta.url)),
    ),
    {
      version: 1,
      edits: [
        { op: 'set', user: 'alice', planet: '1:50:8', ships: { CRUISER: 10 } },
        { op: 'set', user: 'bob', research: { astrophysics: 15 } },
        {
          op: 'ban', user: 'alice', duration: '1d', category: 'bashing', reason: 'Conduct violation', operator_notes: 'Reviewed', force_vacation: true,
          planet: '1:50:8', production: { metal_mine: 20 },
        },
        { op: 'unban', user: 'bob' },
        { op: 'set', user: 'alice', planet: '1:50:8', missiles: { InterplanetaryMissile: 10 } },
        { op: 'queue', user: 'alice', planet: '1:50:8', missiles: { AntiBallisticMissile: 2 } },
      ],
    },
  ])
    assert.ok(check(document), JSON.stringify(check.errors))
  assert.equal(
    check({ version: 1, edits: [{ op: 'set', planet: 'home' }] }),
    false,
  )
  assert.equal(
    check({ version: 1, edits: [{ op: 'set', unknown: true }] }),
    false,
  )
})

test('only bans accept moderation text and each ban requires a nonblank reason', () => {
  const ban = { op: 'ban', user: 'alice', duration: '1h' }
  for (const edit of [
    ban,
    { ...ban, reason: ' \n ' },
    { ...ban, operator_notes: 'Private notes alone' },
    { op: 'unban', user: 'alice', reason: 'Old reason' },
    { op: 'set', user: 'alice', operator_notes: 'Private note' },
  ]) {
    assert.equal(check({ version: 1, edits: [edit] }), false)
  }
})

test('development queues accept unpaid plans and preserve missing host identities', () => {
  const cost = { metal: '50000000', crystal: '30000000', deuterium: '0' }
  const build = { building: 'MetalMine', action: 'Upgrade', target_level: 5, cost }
  const live = { host: { planet: '1:2:8' }, research: 'CombustionDrive', target_level: 4, cost }
  const lost = { ...live, host: { lost: '11111111-0000-4000-8000-000000000001' } }
  const construction = { op: 'queue', planet: '1:1:8', buildings: { MetalMine: 4 }, waiting_buildings: [build] }
  const research = { op: 'queue', planet: '1:1:8', research: { ComputerTechnology: 1 }, waiting_research: [live, lost] }
  assert.ok(check({ version: 1, edits: [construction, research] }), JSON.stringify(check.errors))
  for (const edit of [
    { ...construction, op: 'set' },
    { ...construction, waiting_research: [lost] },
    { ...research, waiting_research: [{ ...live, host: {} }] },
    { ...research, waiting_research: [{ ...live, host: { ...live.host, ...lost.host } }] },
    { ...construction, waiting_buildings: [{ ...build, cost: { ...cost, crystal: -1 } }] },
  ]) {
    assert.equal(check({ version: 1, edits: [edit] }), false)
  }
})

test('scenario bans support only known moderation categories, including uncategorized legacy imports', () => {
  const ban = { op: 'ban', user: 'alice', duration: '1d', reason: 'Conduct violation' }
  const valid = (edit) => check({ version: 1, edits: [edit] })
  assert.ok(valid(ban))
  for (const category of ['bashing', 'harassment', 'inappropriate_content']) {
    assert.ok(valid({ ...ban, category }))
  }
  assert.equal(valid({ ...ban, category: 'custom' }), false)
  assert.equal(valid({ op: 'unban', user: 'alice', category: 'bashing' }), false)
})
