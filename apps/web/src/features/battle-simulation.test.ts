import { expect, it } from 'vitest'
import { smallCombatObservation } from '../../tests/fixtures/small-combat-observation'
import { catalog } from '../../tests/fixtures/simulation-observation-catalog'
import {
  battleFields,
  battleSimulation,
  canSimulateBattle,
  unsupportedBattleForce,
  type Battle,
} from './battle-simulation'
import {
  simulationFields,
  simulationInputs,
  simulationGroupSummary,
} from './combat-simulation-model'
import { withSimulationAllies } from './simulation-allies'

const report: Battle = smallCombatObservation
const [attacker, defender] = report.participants
const base = simulationFields(
  undefined,
  [...catalog, { ...catalog[1], key: { kind: 'Ship', id: 'SmallCargo' } }],
  [{ research: 'WeaponsTechnology', level: 7 }],
)
function draft(payload: Battle, viewer = attacker.owner) {
  const battle = battleSimulation(payload, viewer)
  const fields = battleFields(base, battle)
  return {
    battle,
    fields,
    prepare: (edits: Record<string, string> = {}) =>
      withSimulationAllies(
        simulationInputs(fields, edits),
        fields,
        battle.allies,
        edits,
      ),
  }
}

it('requires personal participation and a target that survived moon destruction', () => {
  expect(canSimulateBattle(report, 'other')).toBe(false)
  expect(canSimulateBattle(report, defender.owner)).toBe(true)
  const destruction = {
    moon_destroyed: true,
    fleet_lost: true,
    diameter_km: 5000,
    moon_chance_ppm: 1,
    fleet_loss_ppm: 1,
    surviving_dreadnoughts: '1',
  }
  expect(
    canSimulateBattle(
      { ...report, moon_destruction: destruction },
      attacker.owner,
    ),
  ).toBe(false)
  const lost = draft({
    ...report,
    moon_destruction: { ...destruction, moon_destroyed: false },
  })
  expect(lost.prepare().inputs).toBeNull()
})

it('adds only reported repairs to surviving defenses, and never imports loot or participant IDs', () => {
  const payload = {
    ...report,
    survivors: [
      { ...defender, units: [{ item: defender.units[1].item, count: '1' }] },
      report.survivors[0],
    ],
  }
  expect(draft(payload).prepare().inputs).toEqual({
    attacker: {
      technology: [7, 0, 0],
      units: [
        { item: attacker.units[0].item, count: 9 },
        { item: attacker.units[1].item, count: 1 },
      ],
    },
    defender: {
      technology: [3, 2, 3],
      units: [{ item: defender.units[1].item, count: 5 }],
    },
  })
})

it('keeps undisclosed repairs and missing survival rows blank until explicitly estimated', () => {
  const incomplete = draft({
    ...report,
    recovered: [],
    permanent_losses: undefined,
  })
  expect(incomplete.prepare().inputs).toBeNull()
  expect(
    incomplete.prepare({ 'defender:Defense:RocketLauncher': '0' }).inputs
      ?.defender.units,
  ).toEqual([])
  const missing = draft({ ...report, survivors: report.survivors.slice(0, 1) })
  expect(missing.prepare().inputs).toBeNull()
  expect(simulationGroupSummary(missing.fields, {}).unknown).toBe(2)
  expect(
    missing
      .prepare({
        'defender:Ship:LightFighter': '3',
        'defender:Defense:RocketLauncher': '5',
      })
      .inputs?.defender.units.map((u) => u.count),
  ).toEqual([3, 5])
  expect(
    draft(report).prepare({ 'attacker:Ship:LightFighter': '' }).inputs,
  ).toBeNull()
})

it('preserves the defender perspective and leaves legacy locations and missing technology unknown', () => {
  const old = draft(
    {
      ...report,
      target_kind: undefined,
      target_name: undefined,
      participants: [
        { ...attacker, location: undefined },
        { ...defender, location: undefined, technology: [2, 3] },
      ],
    },
    defender.owner,
  )
  expect(old.battle.attacking).toBe(false)
  expect(old.battle.origin).toBeUndefined()
  expect(old.battle.targetKind).toBeUndefined()
  expect(old.prepare().inputs).toBeNull()
  expect(
    old.prepare({ 'defender:ArmourTechnology': '1' }).inputs?.attacker
      .technology,
  ).toEqual([3, 2, 3])
})

it('keys allies by fleet, including holdings and repeated owners on opposite sides', () => {
  const ally = {
    ...attacker,
    origin: { Fleet: 'other' },
    technology: [9, 8, 7],
  }
  const holder = {
    ...ally,
    side: 'Defender' as const,
    origin: { Fleet: 'held' },
  }
  const payload = {
    ...report,
    participants: [ally, ...report.participants, holder],
    survivors: [
      { ...holder, units: [{ ...holder.units[0], count: '6' }] },
      ...report.survivors,
      { ...ally, units: [{ ...ally.units[0], count: '2' }] },
    ],
  }
  const { battle, prepare } = draft(payload)
  expect(battle.attacking).toBe(false)
  const inputs = prepare().inputs
  expect(inputs?.attacker.units[0].count).toBe(2)
  expect(inputs?.attacking_allies?.[0].units[0].count).toBe(9)
  expect(inputs?.defending_allies).toEqual([
    {
      technology: [9, 8, 7],
      units: [{ item: holder.units[0].item, count: 6 }],
    },
  ])
  expect(inputs?.defender.units[0].count).toBe(4)
})

it('detects unsupported survivors and preserves counts above simulator limits for editing', () => {
  const { battle, prepare } = draft(report)
  expect(
    unsupportedBattleForce(
      battle.attacker,
      base.filter((f) => f.label !== 'SmallCargo'),
    ),
  ).toBe(true)
  expect(prepare({ 'attacker:Ship:LightFighter': '20000' }).inputs).toBeNull()
})

it('directs unknown and empty holding fleets to the correct allied defender', () => {
  const holder = {
    ...defender,
    origin: { Fleet: 'held' },
    units: [defender.units[0]],
  }
  const { battle, prepare } = draft({
    ...report,
    participants: [...report.participants, holder],
  })
  const key = `${battle.allies[0].id}:attacker:Ship:LightFighter`
  expect(prepare().error).toMatch(
    /Allied defending fleet 1 .*estimate for Light Fighter/,
  )
  expect(prepare({ [key]: '0' }).error).toMatch(
    /Allied defending fleet 1 .*remove this fleet/,
  )
  expect(
    prepare({ [key]: '2' }).inputs?.defending_allies?.[0].units[0].count,
  ).toBe(2)
})
