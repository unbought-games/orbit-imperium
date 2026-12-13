import assert from 'node:assert/strict'
import test from 'node:test'
import { readFileSync } from 'node:fs'
import {
  chance,
  comparisonHref,
  matchups,
  readPlan,
  startingUnits,
} from '../wiki/src/comparison-model.mjs'

const units = JSON.parse(
  readFileSync(new URL('../wiki/catalog.json', import.meta.url)),
).map(({ entry }) => entry)
const ships = units.filter((e) => e.key.kind === 'Ship').map((e) => e.key.id)
const defenses = units
  .filter((e) => e.key.kind === 'Defense')
  .map((e) => e.key.id)

test('every ship and defense opens its own comparison with valid, distinct peers', () => {
  for (const [section, allowed] of [
    ['ships', ships],
    ['defenses', defenses],
  ]) {
    for (const id of allowed) {
      const list = startingUnits(section, id)
      assert.equal(list[0], id)
      assert.ok(list.length >= 2)
      const href = new URL(comparisonHref(section, id), 'https://example.org')
      assert.equal(href.pathname, '/wiki/' + section + '/compare/')
      assert.deepEqual(readPlan(section, allowed, href.search).ids, list)
    }
  }
})

test('shared comparisons preserve order, filter foreign units and validate research levels', () => {
  assert.deepEqual(
    readPlan(
      'ships',
      ships,
      '?units=Bomber%2CCruiser,Bomber,RocketLauncher&ImpulseDrive=5&WeaponsTechnology=-2&ShieldingTechnology=2.5&ArmourTechnology=4294967296&Other=1',
    ),
    { ids: ['Bomber', 'Cruiser'], levels: { ImpulseDrive: 5 } },
  )
  assert.deepEqual(
    readPlan(
      'defenses',
      defenses,
      '?units=RocketLauncher&WeaponsTechnology=10&ImpulseDrive=5',
    ),
    { ids: ['RocketLauncher'], levels: { WeaponsTechnology: 10 } },
  )
  assert.deepEqual(readPlan('ships', ships, '?units=unknown').ids, [
    'Battlecruiser',
    'Battleship',
    'Destroyer',
  ])
  assert.deepEqual(readPlan('ships', ships, '?units=').ids, [])
})

test('rapid fire aligns a common opponent across ships and keeps incoming factors separate', () => {
  const [bc, bs, destroyer] = ['Battlecruiser', 'Battleship', 'Destroyer'].map(
    (id) => units.find((e) => e.key.id === id).ship_statistics.combat,
  )
  const rows = matchups([
    bc.rapid_fire_against,
    bs.rapid_fire_against,
    destroyer.rapid_fire_against,
  ])
  const factors = (list, id) => list.find((r) => r.unit.id === id).factors
  assert.deepEqual(factors(rows, 'Battleship'), ['7', null, null])
  assert.deepEqual(factors(rows, 'EspionageProbe'), ['5', '5', '5'])
  assert.deepEqual(factors(rows, 'Battlecruiser'), [null, null, '2'])
  const directions = matchups([bc.rapid_fire_against, bc.rapid_fire_from])
  assert.equal(directions.length, 9)
  assert.deepEqual(factors(directions, 'Dreadnought'), [null, '15'])
  assert.deepEqual(factors(directions, 'Destroyer'), [null, '2'])
  assert.equal(chance('7'), '85.71%')
  assert.equal(chance('2'), '50%')
})

test('defense rows distinguish a missing opponent bonus from a shared one', () => {
  const batteries = ['RocketLauncher', 'LightLaser', 'PlasmaTurret'].map(
    (id) => units.find((e) => e.key.id === id).technical_data.combat,
  )
  const incoming = matchups(batteries.map((c) => c.rapid_fire_from))
  assert.deepEqual(incoming.find((x) => x.unit.id === 'Bomber').factors, [
    '20',
    '20',
    null,
  ])
  assert.deepEqual(matchups(batteries.map((c) => c.rapid_fire_against)), [])
})
