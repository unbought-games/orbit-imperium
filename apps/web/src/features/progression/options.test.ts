import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { ProgressionBlockers } from './quote-review'
import type { components } from '../../contracts'
import { fleetInventoryRows } from '../fleet-inventory-model'
import { unitCounts } from './unit-counts'
import { expect, it } from 'vitest'
import type { BoundProgressionOptions } from '../../client-model/commands'
import type { ProgressionProps } from './shared'
import {
  manufacturingPreview,
  matchesManufacturingPreview,
  maximumManufacturingQuantity,
} from './manufacturing-preview'
import {
  manufacturingQueue,
  manufacturingQueueCompletion,
} from '../../client-model/manufacturing-queue'
import {
  currentProgressionOptions,
  progressionContext,
  catalogCostContext,
  currentCatalogCost,
  technologyRequest,
} from './options'

const body: ProgressionProps['body'] = {
  id: 'planet',
  kind: 'Planet',
  coordinates: { galaxy: 1, system: 1, position: 1 },
  amounts: { metal: '0', crystal: '20', deuterium: '0' },
  capacity: { metal: '1000', crystal: '1000', deuterium: '1000' },
  levels: {
    MetalMine: 1,
    CrystalMine: 0,
    DeuteriumSynthesizer: 0,
    SolarPlant: 0,
    MetalStorage: 0,
    CrystalStorage: 0,
    DeuteriumTank: 0,
    RoboticsFactory: 0,
    ResearchLab: 0,
    Shipyard: 0,
  },
  fields: 10,
  fields_used: 1,
  fields_reserved: 0,
  energy: { supply: '0', demand: '0', utilization: '1000000' },
  inventories: [],
}
const view: ProgressionProps['view'] = {
  protocol: 3,
  binding: {
    account: 'account',
    player: 'player',
    universe: 'universe',
    epoch: 'epoch',
  },
  request_id: 'request',
  viewer_revision: '1',
  sampled_at: 1000,
  as_of_ms: 1000,
  speed: 1,
  profile_hash: 'profile',
  bodies: [body],
  research: [],
  catalog: [],
  capabilities: [],
  constructions: [],
  fleets: [],
  reports: [],
  destinations: [],
  reports_truncated: false,
  destinations_truncated: false,
  progression: {
    production: [],
    research_operation: null,
    manufacturing: [],
    limits: { max_active_manufacturing_entries: 256 },
  },
}
const proposal: BoundProgressionOptions = {
  protocol: 3,
  binding: view.binding,
  request_id: 'quote',
  viewer_revision: '1',
  sampled_at: 1000,
  as_of_ms: 1000,
  request: { type: 'Upgrade', body: 'planet', building: 'MetalMine' },
  terms_hash: 'hash',
  estimates: null,
  terms: {
    type: 'Building',
    profile_hash: 'profile',
    body: 'planet',
    building: 'MetalMine',
    action: 'Upgrade',
    source_level: 1,
    target_level: 2,
    paid: { metal: '60', crystal: '15', deuterium: '0' },
    duration_ms: 1000,
    formula: 'BuildingRedesign2011',
    facilities: [],
    required_energy: '0',
    reserve_fields: 1,
  },
  blockers: [
    {
      code: 'InsufficientResources',
      requirement: null,
      required: '60',
      actual: '0',
      resource: 'Metal',
      unit: 'MicroResource',
    },
  ],
}

function unitOptions(): BoundProgressionOptions {
  return {
    ...proposal,
    request: {
      type: 'Manufacture',
      body: body.id,
      item: { kind: 'Ship', id: 'SmallCargo' },
      quantity: '1',
    },
    blockers: [],
    terms: {
      type: 'Manufacture',
      body: body.id,
      item: { kind: 'Ship', id: 'SmallCargo' },
      quantity: '1',
      profile_hash: view.profile_hash,
      paid: { metal: '60000000', crystal: '15000000', deuterium: '0' },
      unit_cost: { metal: '60000000', crystal: '15000000', deuterium: '0' },
      unit_duration_ms: 30000,
      formula: 'ManufactureClassic',
      facilities: [],
    },
  }
}

it('derives exact manufacturing cost, duration and live affordability without mutating unit terms', () => {
  const source = unitOptions()
  const current = structuredClone(view)
  current.bodies[0].amounts = {
    metal: '180000000',
    crystal: '45000000',
    deuterium: '0',
  }
  const preview = manufacturingPreview(source, current, '3')!
  expect(preview.terms.paid).toEqual(current.bodies[0].amounts)
  expect(preview.estimates?.final_due_at).toBe(current.sampled_at + 90000)
  expect(preview.blockers).toEqual([])
  expect(preview).not.toHaveProperty('terms_hash')
  current.bodies[0].amounts.metal = '179999999'
  expect(manufacturingPreview(source, current, '3')?.blockers).toMatchObject([
    {
      code: 'InsufficientResources',
      required: '180000000',
      actual: '179999999',
    },
  ])
  expect(source.terms).toMatchObject({
    quantity: '1',
    paid: { metal: '60000000' },
  })
  expect(manufacturingPreview(source, current, '0')).toBeNull()
})

it.each([
  ['179999999', true],
  ['180000000', false],
  ['180000001', false],
])('uses exact manufacturing balances at %s micro metal', (metal, blocked) => {
  const source = unitOptions()
  const current = structuredClone(view)
  current.bodies[0].amounts = { metal, crystal: '45000000', deuterium: '0' }
  const preview = manufacturingPreview(source, current, '3')!
  const validated = {
    ...source,
    request: preview.request,
    terms: preview.terms,
  }
  expect(preview.blockers.length > 0).toBe(blocked)
  expect(currentProgressionOptions(validated, current)?.blockers).toEqual(
    preview.blockers,
  )
  expect(manufacturingPreview(source, current, '2')?.blockers).toEqual([])
  expect(
    manufacturingPreview(source, current, '4')?.blockers.length,
  ).toBeGreaterThan(0)
})

it('fills only whole units payable on the quoted body, including above the JS integer boundary', () => {
  const source = unitOptions()
  if (source.terms?.type !== 'Manufacture') throw Error('fixture')
  const current = structuredClone(view)
  const planet = current.bodies[0]
  const max = () => maximumManufacturingQuantity(source, planet, current)
  source.terms.unit_cost = { metal: '4', crystal: '1', deuterium: '0' }
  source.terms.unit_duration_ms = 1
  planet.amounts = {
    metal: '9007199254740995',
    crystal: '9007199254740995',
    deuterium: '0',
  }
  expect(max()).toBe(2251799813685248n)
  planet.amounts.crystal = '17'
  expect(max()).toBe(17n)
  planet.amounts.metal = '3'
  expect(max()).toBe(0n)
  planet.amounts.metal = '4'
  expect(max()).toBe(1n)
  expect(
    maximumManufacturingQuantity(source, { ...planet, id: 'other' }, current),
  ).toBe(0n)
  for (const code of [
    'PrerequisiteMissing',
    'YardLocked',
    'QueueCapacity',
  ] as const) {
    source.blockers = [{ ...proposal.blockers[0], code }]
    expect(max()).toBe(0n)
  }
})

it('caps Max at the remaining inventory and supported completion time', () => {
  const source = unitOptions()
  if (source.terms?.type !== 'Manufacture') throw Error('fixture')
  const current = structuredClone(view)
  const planet = current.bodies[0]
  planet.amounts = { metal: '900000000', crystal: '900000000', deuterium: '0' }
  current.sampled_at = Number.MAX_SAFE_INTEGER - 90001
  expect(maximumManufacturingQuantity(source, planet, current)).toBe(3n)
  planet.inventories = [
    { item: source.terms.item, count: '9223372036854775806' },
  ]
  expect(maximumManufacturingQuantity(source, planet, current)).toBe(1n)
})

it('blocks numeric overflow and shield dome capacity locally', () => {
  const source = unitOptions()
  expect(
    manufacturingPreview(source, view, '9223372036854775807')?.blockers.map(
      (b) => b.code,
    ),
  ).toContain('NumericRange')
  if (source.terms?.type !== 'Manufacture') throw Error('fixture')
  source.terms.item = { kind: 'Defense', id: 'SmallShieldDome' }
  expect(
    manufacturingPreview(source, view, '2')?.blockers.map((b) => b.code),
  ).toContain('CapacityReserved')
  expect(
    manufacturingPreview(source, view, '1')?.blockers.map((b) => b.code),
  ).not.toContain('CapacityReserved')
})

it.each(['SmallShieldDome', 'LargeShieldDome'] as const)(
  '%s counts only its own completed and queued units on this planet',
  (id) => {
    const source = unitOptions()
    if (source.terms?.type !== 'Manufacture') throw Error('fixture')
    source.terms.item = { kind: 'Defense', id }
    const current = structuredClone(view)
    const other =
      id === 'SmallShieldDome' ? 'LargeShieldDome' : 'SmallShieldDome'
    current.bodies[0].inventories = [
      { item: { kind: 'Defense', id: other }, count: '1' },
    ]
    current.bodies[0].amounts = {
      metal: '900000000',
      crystal: '900000000',
      deuterium: '0',
    }
    const max = () =>
      maximumManufacturingQuantity(source, current.bodies[0], current)
    expect(max()).toBe(1n)
    const capacity = (quantity = '1') =>
      manufacturingPreview(source, current, quantity)!.blockers.map(
        (b) => b.code,
      )
    expect(capacity()).not.toContain('CapacityReserved')
    expect(capacity('2')).toContain('CapacityReserved')
    current.bodies[0].inventories.push({
      item: { kind: 'Defense', id },
      count: '1',
    })
    expect(capacity()).toContain('CapacityReserved')
    expect(max()).toBe(0n)
    current.bodies[0].inventories[1].count = '0'
    expect(capacity()).not.toContain('CapacityReserved')
    expect(max()).toBe(1n)
    current.progression.manufacturing = [
      {
        id: 'dome-batch',
        body: body.id,
        item: { kind: 'Defense', id },
        quantity: '1',
        completed_prefix: '0',
        remaining: '1',
        paid: body.amounts,
        accepted_at: 1000,
        first_start_at: 1000,
        next_due_at: 2000,
        final_due_at: 2000,
        unit_duration_ms: 1000,
        state: 'Producing',
        can_cancel: false,
      },
    ]
    expect(capacity()).toContain('CapacityReserved')
    expect(max()).toBe(0n)
    current.progression.manufacturing[0].body = 'other-planet'
    expect(capacity()).not.toContain('CapacityReserved')
    expect(max()).toBe(1n)
    current.progression.manufacturing[0].body = body.id
    current.progression.manufacturing[0].item = { kind: 'Defense', id: other }
    expect(capacity()).not.toContain('CapacityReserved')
  },
)

it('requires server validation to match the displayed quantity, cost and production time', () => {
  const source = unitOptions()
  const preview = manufacturingPreview(source, view, '3')!
  const validated = {
    ...source,
    request: preview.request,
    terms: preview.terms,
  }
  expect(matchesManufacturingPreview(preview, validated)).toBe(true)
  expect(matchesManufacturingPreview(preview, source)).toBe(false)
  expect(
    matchesManufacturingPreview(preview, {
      ...validated,
      terms: { ...preview.terms, unit_duration_ms: 40000 },
    }),
  ).toBe(false)
})

it('orders all ships and defenses together and appends pending orders for the selected body', () => {
  const current = structuredClone(view)
  const batch = {
    id: 'active',
    body: body.id,
    item: { kind: 'Ship' as const, id: 'SmallCargo' as const },
    quantity: '3',
    completed_prefix: '1',
    remaining: '2',
    paid: body.amounts,
    accepted_at: 100,
    first_start_at: 1000,
    next_due_at: 2000,
    final_due_at: 3000,
    unit_duration_ms: 1000,
    state: 'Producing' as const,
    can_cancel: false as const,
  }
  current.progression.manufacturing = [
    {
      ...batch,
      id: 'queued-defense',
      item: { kind: 'Defense', id: 'RocketLauncher' },
      first_start_at: 3000,
      final_due_at: 5000,
      state: 'PaidQueued',
    },
    { ...batch, id: 'other-body', body: 'other', final_due_at: 9000 },
    batch,
  ]
  const terms = unitOptions().terms!
  if (terms.type !== 'Manufacture') throw Error('fixture')
  const rows = manufacturingQueue(current, body.id, [
    {
      commandId: 'pending',
      operationId: null,
      terms,
      status: 'submitting',
      submittedAt: 1500,
    },
  ])
  expect(rows.map((row) => row.id)).toEqual([
    'active',
    'queued-defense',
    'pending',
  ])
  expect(rows.map((row) => row.status)).toEqual([
    'Producing',
    'Queued',
    'Confirming',
  ])
  expect(rows.map((row) => row.due)).toEqual([2000, 3000, undefined])
  expect(rows.map((row) => row.finalDue)).toEqual([3000, 5000, undefined])
  expect(manufacturingQueueCompletion(rows)).toBeUndefined()
  expect(manufacturingQueueCompletion(rows.slice(0, 1))).toBe(3000)
  expect(manufacturingQueueCompletion(rows.slice(0, 2).reverse())).toBe(5000)
  expect(
    manufacturingQueueCompletion(manufacturingQueue(current, body.id)),
  ).toBe(5000)
  expect(manufacturingQueueCompletion([])).toBeUndefined()
  expect(current.progression.manufacturing[0].id).toBe('queued-defense')
})

it('keeps building cost inputs stable across queues but invalidates changed levels, subjects and profiles', () => {
  const current = structuredClone(view)
  const original = catalogCostContext(view, proposal.request)
  current.bodies[0].fields_reserved = 1
  current.bodies[0].amounts.metal = '999'
  current.constructions.push({
    id: 'work',
    body: 'planet',
    building: 'SolarPlant',
    target_level: 1,
    due_at: 2000,
    paid: { metal: '1', crystal: '0', deuterium: '0' },
  })
  expect(catalogCostContext(current, proposal.request)).toBe(original)
  expect(currentCatalogCost(proposal, current)).toEqual({
    metal: '60',
    crystal: '15',
    deuterium: '0',
  })
  current.bodies[0].levels.MetalMine = 2
  expect(catalogCostContext(current, proposal.request)).not.toBe(original)
  expect(currentCatalogCost(proposal, current)).toBeNull()
  current.bodies[0].levels.MetalMine = 1
  current.profile_hash = 'new-profile'
  expect(currentCatalogCost(proposal, current)).toBeNull()
  current.profile_hash = view.profile_hash
  current.binding.epoch = 'new-epoch'
  expect(currentCatalogCost(proposal, current)).toBeNull()
  expect(
    catalogCostContext(view, {
      type: 'Upgrade',
      body: 'other',
      building: 'MetalMine',
    }),
  ).not.toBe(original)
})

it('replaces stale resource blockers using only the quote subject balances and retains other blockers', () => {
  const current = structuredClone(view)
  current.bodies[0].amounts.metal = '59'
  expect(currentProgressionOptions(proposal, current)?.blockers[0].actual).toBe(
    '59',
  )
  current.bodies[0].amounts.metal = '60'
  expect(currentProgressionOptions(proposal, current)?.blockers).toEqual([])
  const blocked: BoundProgressionOptions = {
    ...proposal,
    blockers: [
      ...proposal.blockers,
      {
        code: 'NoFreeField',
        requirement: null,
        required: null,
        actual: null,
        resource: null,
        unit: null,
      },
    ],
  }
  expect(
    currentProgressionOptions(blocked, current)?.blockers.map((b) => b.code),
  ).toEqual(['NoFreeField'])
  current.bodies.unshift({
    ...body,
    id: 'other',
    amounts: { ...body.amounts, metal: '1000000' },
  })
  current.bodies[1].amounts.metal = '0'
  expect(currentProgressionOptions(proposal, current)?.blockers[0].actual).toBe(
    '0',
  )
  expect(proposal.blockers[0].actual).toBe('0')
  expect(
    currentProgressionOptions(proposal, { ...view, bodies: [] }),
  ).toBeNull()
})

it('preserves resource blockers when the server cannot provide priced terms', () => {
  const unavailable = { ...proposal, terms: null, terms_hash: null }
  expect(currentProgressionOptions(unavailable, view)?.blockers).toEqual(
    proposal.blockers,
  )
})

it('keeps quotes on income and timestamp updates but invalidates structural changes', () => {
  const current = structuredClone(view)
  current.bodies[0].amounts.metal = '100'
  current.as_of_ms += 2000
  current.viewer_revision = '2'
  expect(progressionContext(current)).toBe(progressionContext(view))
  current.bodies[0].levels.MetalMine = 2
  expect(progressionContext(current)).not.toBe(progressionContext(view))
  current.bodies[0].levels.MetalMine = 1
  current.research = [{ research: 'EnergyTechnology', level: 1 }]
  expect(progressionContext(current)).not.toBe(progressionContext(view))
  current.research = []
  current.bodies[0].fields_reserved = 1
  expect(progressionContext(current)).not.toBe(progressionContext(view))
})

it.each(['0', '-1', '1.2', '', '01', '9223372036854775808'])(
  'rejects invalid manufacturing quantity %s',
  (quantity) => {
    expect(
      technologyRequest(
        { kind: 'Ship', id: 'SmallCargo' },
        'planet',
        'Upgrade',
        quantity,
      ),
    ).toBeNull()
  },
)

it('binds valid quantities, research hosts, and demolition subjects exactly', () => {
  expect(
    technologyRequest(
      { kind: 'Ship', id: 'SmallCargo' },
      'planet',
      'Upgrade',
      '9223372036854775807',
    ),
  ).toEqual({
    type: 'Manufacture',
    body: 'planet',
    item: { kind: 'Ship', id: 'SmallCargo' },
    quantity: '9223372036854775807',
  })
  expect(
    technologyRequest(
      { kind: 'Research', id: 'EnergyTechnology' },
      'planet',
      'Upgrade',
      '1',
    ),
  ).toEqual({ type: 'Research', host: 'planet', research: 'EnergyTechnology' })
  expect(
    technologyRequest(
      { kind: 'Building', id: 'MetalMine' },
      'planet',
      'Demolition',
      '1',
    ),
  ).toEqual({ type: 'Demolition', body: 'planet', building: 'MetalMine' })
})

it('unit counts keep exact confirmed orders separate by body and item', () => {
  const entry = {
    key: { kind: 'Ship', id: 'SmallCargo' },
    enabled: true,
    mobile: true,
    body_kinds: ['Planet'],
    requirements: [],
  } as const
  const item = { kind: 'Ship', id: 'SmallCargo' } as const
  const batch = {
    id: 'batch',
    body: body.id,
    item,
    quantity: '9007199254740993',
    completed_prefix: '1',
    remaining: '9007199254740992',
    paid: body.amounts,
    accepted_at: 0,
    first_start_at: 0,
    next_due_at: 1000,
    final_due_at: 2000,
    unit_duration_ms: 1000,
    state: 'Producing',
    can_cancel: false,
  } as const
  const current = {
    ...view,
    progression: {
      ...view.progression,
      manufacturing: [
        batch,
        { ...batch, id: 'other', body: 'other' },
        {
          ...batch,
          id: 'defense',
          item: { kind: 'Defense', id: 'RocketLauncher' } as const,
        },
      ],
    },
  }
  const result = unitCounts(
    current,
    { ...body, inventories: [{ item, count: '9007199254740995' }] },
    { ...entry, body_kinds: ['Planet'], requirements: [] },
  )
  expect(result).toEqual({
    stationed: '9007199254740995',
    ordered: '9007199254740992',
    flying: '0',
  })
})

it('does not invent flying counts for stationary units or unavailable legacy manifests', () => {
  for (const key of [
    { kind: 'Defense', id: 'RocketLauncher' },
    { kind: 'Ship', id: 'SolarSatellite' },
    { kind: 'Ship', id: 'LightFighter' },
  ] as const) {
    const result = unitCounts(view, body, {
      key,
      enabled: true,
      mobile: key.id === 'LightFighter',
      body_kinds: ['Planet'],
      requirements: [],
    })
    expect(result.flying).toBeNull()
  }
})

it('counts only owned protocol 4 fleets launched from the inspected body', () => {
  const origin = body.id
  const intent: components['schemas']['FleetIntent4'] = {
    origin,
    destination: {
      type: 'Body',
      id: 'target',
      expected_kind: 'Planet',
      expected_owner: 'owner',
    },
    mission: 'Transport',
    ships: [],
    cargo: { metal: '0', crystal: '0', deuterium: '0' },
    speed_percent: 100,
  }
  const fleet = {
    id: 'fleet',
    intent,
    origin: body.coordinates,
    destination: body.coordinates,
    leg: 'Returning' as const,
    ships: [{ ship_type: 'LightFighter' as const, count: '9007199254740993' }],
    cargo: body.amounts,
    due_at: 1000,
    launched_at: 0,
    duration_ms: 1000,
    paid_fuel: '0',
    can_recall: false,
  }
  const current: ProgressionProps['view'] = {
    ...view,
    protocol: 4,
    missions: {
      fleets: [
        fleet,
        { ...fleet, id: 'other', intent: { ...intent, origin: 'other' } },
      ],
      incoming: [],
      score_value_micro: '0',
      fleet_slots: '2',
    },
  }
  expect(
    unitCounts(current, body, {
      key: { kind: 'Ship', id: 'LightFighter' },
      enabled: true,
      mobile: true,
      body_kinds: ['Planet'],
      requirements: [],
    }).flying,
  ).toBe('9007199254740993')
})

it('hides only known empty inventory rows, preserving unknown legacy flight counts', () => {
  const catalog: components['schemas']['CatalogEntry3'][] = [
    ...(['SmallCargo', 'LightFighter', 'SolarSatellite'] as const).map(
      (id) => ({
        key: { kind: 'Ship' as const, id },
        enabled: true,
        mobile: id !== 'SolarSatellite',
        body_kinds: ['Planet' as const],
        requirements: [],
      }),
    ),
    {
      key: { kind: 'Defense', id: 'RocketLauncher' },
      enabled: true,
      mobile: false,
      body_kinds: ['Planet'],
      requirements: [],
    },
  ]
  expect(
    fleetInventoryRows({ ...view, catalog }, body).map(
      ({ entry }) => entry.key.id,
    ),
  ).toEqual(['LightFighter'])
  const current: components['schemas']['BoundView4'] = {
    ...view,
    protocol: 4,
    catalog,
    missions: {
      fleets: [],
      incoming: [],
      score_value_micro: '0',
      fleet_slots: '3',
    },
  }
  expect(fleetInventoryRows(current, body)).toEqual([])
  expect(
    fleetInventoryRows(current, {
      ...body,
      inventories: [
        {
          item: { kind: 'Ship', id: 'SolarSatellite' },
          count: '9007199254740993',
        },
      ],
    }).map(({ entry, counts }) => ({ id: entry.key.id, ...counts })),
  ).toEqual([
    {
      id: 'SolarSatellite',
      stationed: '9007199254740993',
      flying: null,
      ordered: '0',
      total: '9007199254740993',
    },
  ])
})

function researchOptions(): BoundProgressionOptions {
  return {
    ...proposal,
    request: { type: 'Research', host: body.id, research: 'EnergyTechnology' },
    terms: {
      type: 'Research',
      profile_hash: view.profile_hash,
      host: body.id,
      research: 'EnergyTechnology',
      source_level: 0,
      target_level: 1,
      paid: { metal: '0', crystal: '800000000', deuterium: '400000000' },
      duration_ms: 1000,
      formula: 'ResearchClassic',
      labs: [],
      effective_lab: '1',
      required_energy: '0',
    },
  }
}

it('uses authoritative next research level and per-unit manufacturing costs', () => {
  const research = researchOptions()
  expect(currentCatalogCost(research, view)).toEqual({
    metal: '0',
    crystal: '800000000',
    deuterium: '400000000',
  })
  const current = structuredClone(view)
  const context = catalogCostContext(current, research.request)
  current.research = [{ research: 'EnergyTechnology', level: 1 }]
  expect(catalogCostContext(current, research.request)).not.toBe(context)
  expect(currentCatalogCost(research, current)).toBeNull()
  const manufacture = unitOptions()
  if (manufacture.terms?.type !== 'Manufacture') throw Error('fixture')
  manufacture.terms.quantity = '5'
  manufacture.terms.paid.metal = '300000000'
  expect(currentCatalogCost(manufacture, current)?.metal).toBe('60000000')
})

it.each([researchOptions(), unitOptions()])(
  'keeps catalog costs across balances and queues, rejects stale sessions and profiles ($request.type)',
  (source) => {
    const current = structuredClone(view)
    const context = catalogCostContext(current, source.request)
    current.bodies[0].amounts.metal = '999999999'
    current.bodies[0].levels.ResearchLab = 5
    current.bodies[0].inventories = [
      { item: { kind: 'Ship', id: 'SmallCargo' }, count: '20' },
    ]
    current.progression.research_operation = {
      id: 'work',
      host: body.id,
      research: 'CombustionDrive',
      source_level: 0,
      target_level: 1,
      paid: body.amounts,
      started_at: 1000,
      due_at: 2000,
      labs: [],
      effective_lab: '1',
      can_cancel: true,
    }
    current.sampled_at += 1000
    current.viewer_revision = '2'
    expect(catalogCostContext(current, source.request)).toBe(context)
    expect(currentCatalogCost(source, current)).not.toBeNull()
    current.binding.epoch = 'new-epoch'
    expect(catalogCostContext(current, source.request)).not.toBe(context)
    expect(currentCatalogCost(source, current)).toBeNull()
    current.binding.epoch = view.binding.epoch
    current.profile_hash = 'new-profile'
    expect(catalogCostContext(current, source.request)).not.toBe(context)
    expect(currentCatalogCost(source, current)).toBeNull()
    expect(currentCatalogCost(source, { ...view, bodies: [] })).toBeNull()
    expect(currentCatalogCost({ ...source, terms: null }, view)).toBeNull()
  },
)

it('ignores body presentation metadata while preserving live affordability', () => {
  const current = structuredClone(view)
  current.bodies[0].name = 'Renamed elsewhere'
  current.bodies[0].diameter_km = 12000
  current.bodies[0].amounts.metal = '60'
  current.viewer_revision = '99'
  current.sampled_at += 1000
  expect(progressionContext(current)).toBe(progressionContext(view))
  expect(currentProgressionOptions(proposal, current)?.blockers).toEqual([])
  current.bodies[0].amounts.metal = '59'
  expect(currentProgressionOptions(proposal, current)?.blockers).toMatchObject([
    { code: 'InsufficientResources', actual: '59' },
  ])
})

it.each([
  (v: typeof view) => {
    v.bodies[0].levels.RoboticsFactory++
  },
  (v: typeof view) => {
    v.bodies[0].fields_reserved++
  },
  (v: typeof view) => {
    v.bodies[0].energy.supply = '100'
  },
  (v: typeof view) => {
    v.bodies[0].max_temperature = 50
  },
  (v: typeof view) => {
    v.profile_hash = 'changed'
  },
  (v: typeof view) => {
    v.binding.epoch = 'new'
  },
  (v: typeof view) => {
    v.research.push({ research: 'EnergyTechnology', level: 1 })
  },
])('invalidates actual quote and eligibility dependencies %#', (change) => {
  const current = structuredClone(view)
  change(current)
  expect(progressionContext(current)).not.toBe(progressionContext(view))
})

it.each(['PrerequisiteMissing', 'NoFreeField', 'ActiveConstruction'] as const)(
  'preserves server restriction %s even when every resource is affordable',
  (code) => {
    const current = structuredClone(view)
    current.bodies[0].amounts = {
      metal: '60000000',
      crystal: '15000000',
      deuterium: '0',
    }
    const blocker = {
      code,
      requirement: null,
      required: null,
      actual: null,
      resource: null,
      unit: null,
    }
    const source = { ...proposal, blockers: [blocker] }
    expect(currentProgressionOptions(source, current)?.blockers).toEqual([
      blocker,
    ])
    expect(source.blockers).toEqual([blocker])
    expect(
      renderToStaticMarkup(
        createElement(ProgressionBlockers, { proposal: source }),
      ),
    ).toContain(code.replace(/([a-z])([A-Z])/g, '$1 $2'))
  },
)

it('keeps an unfunded queue offer actionable without removing capacity blockers', () => {
  const current = structuredClone(view)
  current.bodies[0].amounts = { metal: '0', crystal: '0', deuterium: '0' }
  const queued = { ...researchOptions(), queue_position: 2, blockers: [] }
  expect(currentProgressionOptions(queued, current)?.blockers).toEqual([])
  const full = {
    ...queued,
    blockers: [
      {
        code: 'QueueCapacity' as const,
        actual: null,
        required: null,
        requirement: null,
        resource: null,
        unit: null,
      },
    ],
  }
  expect(currentProgressionOptions(full, current)?.blockers).toEqual(
    full.blockers,
  )
})
