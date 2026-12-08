import { empireTotals } from '../features/empire-model'
import { describe, expect, it, vi } from 'vitest'
import { galaxyFlights, pendingProbe, probeAvailability } from './galaxy-fleets'
import { sendGalaxyProbe } from './send-galaxy-probe'
import type { components } from '../contracts'
import type { Attempt, BoundProgressionOptions, Command } from './commands'
import { attemptKey } from './commands'
import { createGameStore, type GameState } from './game-store'
import { buildingProgress } from './building-progress'
import { researchProgress } from './research-progress'
import {
  activeGameplayBanUntil,
  currentServerTime,
  nextWorkDelay,
  pendingConstruction,
  projectGameView,
  pendingWork,
  matchesQuote,
  canSubmitIntent,
  pendingFleetLaunches,
  pendingFleetCargo,
  occupiedFleetSlots,
  snapshotNeedsReceipt,
  pendingBody,
  pendingCommand,
  canSubmitQuote,
  type SubmittedIntent,
} from './game-projection'

type S = components['schemas']
export function snapshot(): S['BoundView4'] {
  return {
    protocol: 4,
    binding: { account: 'a', player: 'p', universe: 'u', epoch: 'e' },
    request_id: 'r',
    viewer_revision: '1',
    sampled_at: 1000,
    as_of_ms: 1000,
    progress: {
      sampled_at: 1000,
      scopes: [],
      minimum_revision_pending: false,
      projection_limit: null,
    },
    speed: 10,
    profile_hash: 'profile',
    research: [],
    catalog: [],
    capabilities: [],
    constructions: [],
    fleets: [],
    reports: [],
    destinations: [],
    reports_truncated: false,
    destinations_truncated: false,
    bodies: [
      {
        id: 'body',
        kind: 'Planet',
        coordinates: { galaxy: 1, system: 1, position: 1 },
        amounts: { metal: '1000', crystal: '1000', deuterium: '1000' },
        capacity: { metal: '2000', crystal: '2000', deuterium: '2000' },
        levels: {
          MetalMine: 1,
          CrystalMine: 1,
          DeuteriumSynthesizer: 1,
          SolarPlant: 1,
          MetalStorage: 0,
          CrystalStorage: 0,
          DeuteriumTank: 0,
          RoboticsFactory: 0,
          ResearchLab: 1,
          Shipyard: 1,
        },
        fields: 100,
        fields_used: 6,
        fields_reserved: 0,
        energy: { supply: '100', demand: '50', utilization: '1000000' },
        inventories: [
          { item: { kind: 'Ship', id: 'SmallCargo' }, count: '10' },
        ],
      },
    ],
    progression: {
      production: [
        {
          body: 'body',
          settings_revision: '1',
          editable: ['metal_mine'],
          settings: {
            metal_mine: 100,
            crystal_mine: 100,
            deuterium_synthesizer: 100,
            solar_plant: 100,
            fusion_reactor: 100,
            solar_satellite: 100,
          },
          gross_per_hour: {
            metal: '3600000',
            crystal: '1800000',
            deuterium: '3600000',
          },
          fuel_deuterium_per_hour: '5400000',
          net_deuterium_per_hour: { sign: 'Negative', magnitude: '1800000' },
          energy_supply: '100',
          energy_demand: '50',
          utilization: '1000000',
          fuel_utilization: '1000000',
        },
      ],
      research_operation: null,
      manufacturing: [],
      limits: { max_active_manufacturing_entries: 256 },
    },
    missions: {
      fleets: [],
      incoming: [],
      score_value_micro: '0',
      fleet_slots: '1',
    },
  }
}

function state(): GameState {
  return {
    ...createGameStore().getState(),
    view: snapshot(),
    receivedAt: 100,
    now: 100,
  }
}
function quote(): BoundProgressionOptions {
  const view = snapshot()
  return {
    protocol: 4,
    binding: view.binding,
    request_id: 'q',
    viewer_revision: '1',
    sampled_at: 1000,
    as_of_ms: 1000,
    request: { type: 'Upgrade', body: 'body', building: 'MetalMine' },
    terms_hash: 'hash',
    blockers: [],
    estimates: null,
    terms: {
      type: 'Building',
      profile_hash: 'profile',
      body: 'body',
      building: 'MetalMine',
      action: 'Upgrade',
      source_level: 1,
      target_level: 2,
      paid: { metal: '600', crystal: '150', deuterium: '0' },
      duration_ms: 5000,
      formula: 'BuildingRedesign2011',
      facilities: [],
      required_energy: '0',
      reserve_fields: 1,
    },
  }
}
function intent(
  s: GameState,
  command: Command,
  evidence?: SubmittedIntent['quote'],
) {
  const key = attemptKey(s.view!.binding, 'command')
  const a: Attempt = {
    envelope: {
      protocol: 4,
      binding: s.view!.binding,
      command_id: 'command',
      command,
      presence: null,
    },
    status: 'submitting',
    receipt: null,
    reconciled: false,
  }
  s.attempts = new Map([[key, a]])
  s.intents = new Map([
    [key, { quote: evidence, submittedAt: 1000, baseRevision: '1' }],
  ])
  return a
}
const upgrade: Command = {
  type: 'StartUpgrade',
  body: 'body',
  building: 'MetalMine',
  expected_terms_hash: 'hash',
}

describe.each(['building', 'research'] as const)(
  '%s progress precedence',
  (domain) => {
    function fixture() {
      const s = state()
      const view = s.view as S['BoundView4']
      view.progress!.command_references = true
      const proposal = quote()
      const command: Command =
        domain === 'building'
          ? upgrade
          : {
              type: 'StartResearch',
              host: 'body',
              research: 'EnergyTechnology',
              expected_terms_hash: 'hash',
            }
      if (domain === 'research') {
        proposal.request = {
          type: 'Research',
          host: 'body',
          research: 'EnergyTechnology',
        }
        proposal.terms = {
          type: 'Research',
          profile_hash: 'profile',
          host: 'body',
          research: 'EnergyTechnology',
          source_level: 0,
          target_level: 1,
          paid: { metal: '100', crystal: '200', deuterium: '300' },
          duration_ms: 5000,
          formula: 'ResearchClassic',
          labs: [],
          effective_lab: '1',
          required_energy: '0',
        }
      }
      const parent = intent(s, command, proposal)
      const progress = () =>
        domain === 'building'
          ? buildingProgress(s, 'body')
          : researchProgress(s)
      const cancelType: 'CancelConstruction' | 'CancelResearch' =
        domain === 'building' ? 'CancelConstruction' : 'CancelResearch'
      function confirm() {
        const common = {
          id: 'work',
          target_level: 3,
          due_at: 20000,
          paid: { metal: '400', crystal: '500', deuterium: '600' },
        }
        if (domain === 'building')
          view.constructions = [
            { ...common, body: 'body', building: 'MetalMine' },
          ]
        else
          view.progression.research_operation = {
            ...common,
            host: 'body',
            research: 'EnergyTechnology',
            source_level: 2,
            started_at: 1000,
            labs: [],
            effective_lab: '1',
            can_cancel: true,
          }
      }
      function cancel(operation: string) {
        const attempt: Attempt = {
          ...parent,
          envelope: {
            ...parent.envelope,
            command_id: 'cancel',
            command: { type: cancelType, operation },
          },
          status: 'submitting',
          receipt: null,
        }
        const key = attemptKey(view.binding, 'cancel')
        s.attempts.set(key, attempt)
        s.intents.set(key, { submittedAt: 1000, baseRevision: '1' })
        return attempt
      }
      return { s, view, parent, progress, confirm, cancel, cancelType }
    }

    it('keeps accepted pending work confirming and lets cancellation override uncertain work', () => {
      const { parent, view, progress, cancel } = fixture()
      expect(progress()).toMatchObject({
        status: 'Confirming',
        operationId: null,
        canCancel: false,
      })
      parent.status = 'pending'
      parent.receipt = {
        protocol: 4,
        binding: view.binding,
        command_id: 'command',
        status: 'Pending',
        admitted_at: 2000,
        executed_at: null,
      }
      expect(progress()).toMatchObject({
        status: 'Confirming',
        operationId: 'command',
        canCancel: true,
        dueAt: 7000,
        secondsRemaining: 6,
      })
      parent.status = 'uncertain'
      expect(progress()?.status).toBe('Awaiting confirmation')
      const cancellation = cancel('command')
      expect(progress()).toMatchObject({
        status: 'Cancelling',
        canCancel: false,
      })
      cancellation.status = 'uncertain'
      expect(progress()?.status).toBe('Cancelling')
      cancellation.status = 'rejected'
      expect(progress()).toMatchObject({
        status: 'Awaiting confirmation',
        canCancel: true,
      })
    })

    it('prefers confirmed facts and only shows matching active cancellation attempts', () => {
      const { s, view, parent, progress, confirm, cancel, cancelType } =
        fixture()
      parent.status = 'uncertain'
      confirm()
      expect(progress()).toMatchObject({
        status: 'In progress',
        operationId: 'work',
        targetLevel: 3,
        dueAt: 20000,
        paid: { metal: '400', crystal: '500', deuterium: '600' },
      })
      const cancellation = cancel('another-work')
      expect(progress()?.status).toBe('In progress')
      cancellation.envelope.command = {
        type: domain === 'building' ? 'CancelResearch' : 'CancelConstruction',
        operation: 'work',
      }
      expect(progress()?.status).toBe('In progress')
      cancellation.envelope.command = { type: cancelType, operation: 'work' }
      expect(progress()).toMatchObject({
        status: 'Cancelling',
        canCancel: false,
      })
      cancellation.reconciled = true
      expect(progress()?.status).toBe('In progress')
      cancellation.reconciled = false
      cancellation.status = 'committed'
      cancellation.receipt = {
        protocol: 4,
        binding: view.binding,
        command_id: 'cancel',
        status: 'Committed',
        admitted_at: 1000,
        executed_at: 1000,
        minimum_viewer_revision: '2',
        result_ids: [],
      }
      expect(progress()?.status).toBe('Cancelling')
      view.viewer_revision = '2'
      expect(progress()).toMatchObject({
        status: 'In progress',
        canCancel: true,
      })
      // An elapsed countdown cannot complete authoritative work locally.
      s.now += 30000
      expect(progress()).toMatchObject({
        status: 'In progress',
        countdown: 'Awaiting confirmation',
        secondsRemaining: null,
      })
    })

    it('keeps eligibility separate from the displayed cancellation status', () => {
      const { s, view, progress, confirm } = fixture()
      confirm()
      s.attempts.clear()
      s.intents.clear()
      if (view.progression.research_operation) {
        view.progression.research_operation.can_cancel = false
        expect(progress()).toMatchObject({
          status: 'In progress',
          canCancel: false,
        })
        view.progression.research_operation.can_cancel = true
      }
      expect(progress()).toMatchObject({
        status: 'In progress',
        canCancel: true,
      })
      intent(s, upgrade)
      s.intents.clear() // A restored command on this body blocks another mutation.
      expect(progress()).toMatchObject({
        status: 'In progress',
        canCancel: false,
      })
    })
  },
)

describe('building tile progress', () => {
  it('derives the target and countdown from confirmed work without completing it locally', () => {
    const s = state()
    s.view!.constructions = [
      {
        id: 'work',
        body: 'body',
        building: 'MetalMine',
        target_level: 2,
        due_at: 110000,
        paid: { metal: '0', crystal: '0', deuterium: '0' },
      },
    ]
    expect(buildingProgress(s, 'other')).toBeNull()
    expect(buildingProgress(s, 'body')).toMatchObject({
      building: 'MetalMine',
      targetLevel: 2,
      direction: 'up',
      countdown: '1m 49s',
      secondsRemaining: 109,
      dueAt: 110000,
      status: 'In progress',
      operationId: 'work',
      canCancel: true,
    })
    s.now += 2000
    expect(buildingProgress(s, 'body')?.countdown).toBe('1m 47s')
    s.now += 200000
    expect(buildingProgress(s, 'body')?.countdown).toBe('Awaiting confirmation')
    expect(buildingProgress(s, 'body')?.secondsRemaining).toBeNull()
    expect(s.view!.bodies[0].levels.MetalMine).toBe(1)
    s.view!.constructions = []
    expect(buildingProgress(s, 'body')).toBeNull()
  })
  it('shows submitted work immediately and removes rejected work', () => {
    const s = state()
    const attempt = intent(s, upgrade, quote())
    expect(buildingProgress(s, 'body')).toMatchObject({
      targetLevel: 2,
      countdown: '5s',
      status: 'Confirming',
      operationId: null,
      canCancel: false,
    })
    attempt.status = 'uncertain'
    expect(buildingProgress(s, 'body')?.status).toBe('Awaiting confirmation')
    attempt.status = 'rejected'
    expect(buildingProgress(s, 'body')).toBeNull()
  })
  it('keeps demolition and cancellation distinct from upgrading', () => {
    const s = state()
    s.view!.constructions = [
      {
        id: 'work',
        body: 'body',
        building: 'MetalMine',
        target_level: 0,
        due_at: 3662000,
        paid: { metal: '0', crystal: '0', deuterium: '0' },
      },
    ]
    expect(buildingProgress(s, 'body')).toMatchObject({
      direction: 'down',
      targetLevel: 0,
      countdown: '1h 1m',
    })
    const attempt = intent(s, { type: 'CancelConstruction', operation: 'work' })
    expect(buildingProgress(s, 'body')?.status).toBe('Cancelling')
    expect(buildingProgress(s, 'body')?.canCancel).toBe(false)
    attempt.status = 'rejected'
    expect(buildingProgress(s, 'body')?.status).toBe('In progress')
    expect(buildingProgress(s, 'body')?.canCancel).toBe(true)
  })
})

describe('one live game projection', () => {
  it('uses monotonic elapsed time, exact per-hour rates, negative fuel and storage caps', () => {
    const s = state()
    s.now = 1100
    expect(currentServerTime(s)).toBe(2000)
    expect(projectGameView(s)?.bodies[0].amounts).toEqual({
      metal: '2000',
      crystal: '1500',
      deuterium: '500',
    })
    s.now = 4100
    expect(projectGameView(s)?.bodies[0].amounts).toEqual({
      metal: '2000',
      crystal: '2000',
      deuterium: '0',
    })
    expect(s.view?.bodies[0].amounts.metal).toBe('1000')
  })
  it('preserves above-cap stocks and stops extrapolation at a known economy change', () => {
    const s = state()
    s.view!.bodies[0].amounts.metal = '3000'
    s.view!.constructions = [
      {
        id: 'operation',
        body: 'body',
        building: 'MetalMine',
        target_level: 2,
        due_at: 1500,
        paid: { metal: '60', crystal: '0', deuterium: '0' },
      },
    ]
    s.now = 5100
    expect(projectGameView(s)?.bodies[0].amounts).toEqual({
      metal: '3000',
      crystal: '1250',
      deuterium: '750',
    })
  })
  it.each([3, 4] as const)(
    'integrates protocol %i signed rates at empty, full and overfull storage',
    (protocol) => {
      for (const [amount, metal, deuterium] of [
        ['0', '1000', '0'],
        ['2000', '2000', '1500'],
        ['3000', '3000', '2500'],
      ]) {
        const s = state()
        s.view =
          protocol === 4
            ? snapshot()
            : { ...snapshot(), protocol, capabilities: [] }
        s.view.bodies[0].amounts = {
          metal: amount,
          crystal: amount,
          deuterium: amount,
        }
        s.now = 1100
        expect(projectGameView(s)?.bodies[0].amounts).toEqual({
          metal,
          crystal: amount === '0' ? '500' : amount,
          deuterium,
        })
      }
    },
  )
  it.each([3, 4] as const)(
    'keeps protocol %i stocks unchanged when production is missing',
    (protocol) => {
      const s = state()
      s.view =
        protocol === 4
          ? snapshot()
          : { ...snapshot(), protocol, capabilities: [] }
      s.view.progression.production = []
      s.now = 1100
      expect(projectGameView(s)?.bodies[0].amounts).toEqual(
        s.view.bodies[0].amounts,
      )
    },
  )
  it('integrates legacy body production without progression data', () => {
    const s = state()
    const modern = snapshot()
    s.view = {
      protocol: 2,
      binding: modern.binding,
      request_id: modern.request_id,
      viewer_revision: modern.viewer_revision,
      sampled_at: modern.sampled_at,
      as_of_ms: modern.as_of_ms,
      progress: modern.progress,
      speed: modern.speed,
      profile_hash: modern.profile_hash,
      research: [],
      catalog: [],
      capabilities: [],
      constructions: [],
      fleets: [],
      reports: [],
      destinations: [],
      reports_truncated: false,
      destinations_truncated: false,
      bodies: [
        {
          ...modern.bodies[0],
          inventories: [],
          levels: {
            MetalMine: 1,
            CrystalMine: 1,
            DeuteriumSynthesizer: 1,
            SolarPlant: 1,
          },
          production: { metal: '3600000', crystal: '0', deuterium: '1800000' },
        },
      ],
    }
    s.now = 1100
    expect(projectGameView(s)?.bodies[0].amounts).toEqual({
      metal: '2000',
      crystal: '1000',
      deuterium: '1500',
    })
  })
  it('reserves quote payment immediately and exposes an estimated queue without fabricating operation IDs', () => {
    const s = state()
    intent(s, upgrade, quote())
    expect(projectGameView(s)?.bodies[0].amounts).toEqual({
      metal: '400',
      crystal: '850',
      deuterium: '1000',
    })
    expect(pendingConstruction(s, 'body')).toMatchObject({
      commandId: 'command',
      operationId: null,
      target_level: 2,
      startedAt: 1000,
      due_at: 6000,
      status: 'submitting',
    })
    expect(projectGameView(s)?.constructions).toEqual([])
  })
  it('accrues production after spending at full storage', () => {
    const s = state()
    s.view!.bodies[0].amounts.metal = '2000'
    intent(s, upgrade, quote())
    s.now = 600
    expect(projectGameView(s)?.bodies[0].amounts.metal).toBe('1900')
  })
  it('rolls back rejected reservations and retains uncertain reservations on the original revision', () => {
    const s = state(),
      a = intent(s, upgrade, quote())
    a.status = 'uncertain'
    expect(projectGameView(s)?.bodies[0].amounts.metal).toBe('400')
    a.status = 'rejected'
    expect(projectGameView(s)?.bodies[0].amounts.metal).toBe('1000')
    expect(pendingConstruction(s, 'body')).toBeNull()
  })
  it('does not double debit a snapshot that arrives before the receipt', () => {
    const s = state()
    intent(s, upgrade, quote())
    s.view!.viewer_revision = '2'
    s.view!.bodies[0].amounts.metal = '400'
    expect(projectGameView(s)?.bodies[0].amounts.metal).toBe('400')
  })
  it('retains a committed reservation until its receipt revision, then removes it atomically with the snapshot', () => {
    const s = state(),
      a = intent(s, upgrade, quote())
    a.status = 'committed'
    a.receipt = {
      protocol: 4,
      binding: s.view!.binding,
      command_id: 'command',
      admitted_at: 1000,
      executed_at: 1100,
      status: 'Committed',
      minimum_viewer_revision: '3',
      result_ids: ['real-operation'],
    }
    s.view!.viewer_revision = '2'
    expect(projectGameView(s)?.bodies[0].amounts.metal).toBe('400')
    expect(pendingConstruction(s, 'body')?.operationId).toBe('real-operation')
    s.view!.viewer_revision = '3'
    s.view!.bodies[0].amounts.metal = '400'
    expect(projectGameView(s)?.bodies[0].amounts.metal).toBe('400')
    expect(pendingConstruction(s, 'body')).toBeNull()
  })
  it('refunds cancellation immediately and restores the operation on rejection', () => {
    const s = state()
    const work = {
      id: 'operation',
      body: 'body',
      building: 'MetalMine' as const,
      target_level: 2,
      due_at: 6000,
      paid: { metal: '600', crystal: '150', deuterium: '0' },
    }
    s.view!.constructions = [work]
    const a = intent(s, { type: 'CancelConstruction', operation: 'operation' })
    expect(projectGameView(s)?.bodies[0].amounts.metal).toBe('1600')
    expect(projectGameView(s)?.constructions).toEqual([])
    a.status = 'rejected'
    expect(projectGameView(s)?.bodies[0].amounts.metal).toBe('1000')
    expect(projectGameView(s)?.constructions).toHaveLength(1)
  })
  it('keeps next body actions disabled after optimistic cancellation until the confirmed snapshot includes it', () => {
    const s = state()
    s.view!.constructions = [
      {
        id: 'operation',
        body: 'body',
        building: 'MetalMine',
        target_level: 2,
        due_at: 6000,
        paid: { metal: '600', crystal: '150', deuterium: '0' },
      },
    ]
    const attempt = intent(s, {
      type: 'CancelConstruction',
      operation: 'operation',
    })
    expect(projectGameView(s)?.constructions).toEqual([])
    expect(pendingBody(s, 'body')).toBe(true)
    expect(pendingBody(s, 'other-body')).toBe(false)
    attempt.status = 'committed'
    attempt.receipt = {
      protocol: 4,
      binding: s.view!.binding,
      command_id: 'command',
      admitted_at: 1000,
      executed_at: 1000,
      status: 'Committed',
      minimum_viewer_revision: '2',
      result_ids: [],
    }
    expect(pendingBody(s, 'body')).toBe(true)
    s.view!.viewer_revision = '2'
    s.view!.constructions = []
    expect(pendingBody(s, 'body')).toBe(false)
  })
  it('releases a body lock after cancellation rejection and retains restored unresolved cancellation locks', () => {
    const s = state()
    const attempt = intent(s, {
      type: 'CancelConstruction',
      operation: 'missing-operation',
    })
    s.intents = new Map()
    expect(pendingBody(s, 'body')).toBe(true)
    attempt.status = 'rejected'
    expect(pendingBody(s, 'body')).toBe(false)
  })
  it('reserves fleet cargo, fuel and stationed ships together without losing wealth during confirmation', () => {
    const s = state()
    const fleet: S['FleetTerms4'] = {
      intent: {
        origin: 'body',
        destination: {
          type: 'Body',
          id: 'other',
          expected_owner: 'other-player',
          expected_kind: 'Planet',
        },
        mission: 'Transport',
        ships: [{ owner: 'p', ship_type: 'SmallCargo', count: '3' }],
        cargo: { metal: '300', crystal: '100', deuterium: '50' },
        speed_percent: 100,
      },
      profile_hash: 'profile',
      distance: 1,
      speeds: [],
      duration_ms: 10000,
      fuel: '75',
      capacity: '1000',
      maximum_payload: '925',
      slot_limit: '1',
      terms_hash: 'fleet-hash',
    }
    const launch = intent(
      s,
      {
        type: 'World',
        action: {
          type: 'LaunchFleet',
          intent: fleet.intent,
          expected_terms_hash: fleet.terms_hash,
        },
      },
      fleet,
    )
    const wealth = () => empireTotals(projectGameView(s)!, pendingFleetCargo(s))
    expect(wealth().launching).toEqual(fleet.intent.cargo)
    expect(wealth().total).toEqual({
      metal: '1000',
      crystal: '1000',
      deuterium: '925',
    })
    const projected = projectGameView(s)
    expect(projected?.bodies[0].amounts).toEqual({
      metal: '700',
      crystal: '900',
      deuterium: '875',
    })
    expect(
      projected?.protocol === 4 && projected.bodies[0].inventories[0].count,
    ).toBe('7')
    expect(pendingFleetLaunches(s)).toHaveLength(1)
    expect(occupiedFleetSlots(s)).toBe(1)
    launch.status = 'uncertain'
    expect(wealth().total).toEqual({
      metal: '1000',
      crystal: '1000',
      deuterium: '925',
    })
    expect(occupiedFleetSlots(s)).toBe(1)
    launch.status = 'pending'
    const savedIntents = s.intents
    s.intents = new Map()
    expect(pendingFleetCargo(s)).toEqual([])
    expect(wealth().total).toEqual({
      metal: '1000',
      crystal: '1000',
      deuterium: '1000',
    })
    expect(occupiedFleetSlots(s)).toBe(1)
    s.intents = savedIntents
    launch.status = 'rejected'
    expect(pendingFleetCargo(s)).toEqual([])
    expect(wealth().total).toEqual({
      metal: '1000',
      crystal: '1000',
      deuterium: '1000',
    })
    expect(occupiedFleetSlots(s)).toBe(0)
    launch.status = 'committed'
    launch.receipt = {
      protocol: 4,
      binding: s.view!.binding,
      command_id: 'command',
      admitted_at: 1000,
      executed_at: 1000,
      status: 'Committed',
      minimum_viewer_revision: '2',
      result_ids: ['fleet'],
    }
    expect(occupiedFleetSlots(s)).toBe(1)
    expect(wealth().total).toEqual({
      metal: '1000',
      crystal: '1000',
      deuterium: '925',
    })
    if (s.view?.protocol !== 4) throw Error('fixture protocol')
    s.view.viewer_revision = '2'
    s.view.bodies[0].amounts = projected!.bodies[0].amounts
    s.view.missions.fleets = [
      {
        id: 'fleet',
        intent: fleet.intent,
        origin: s.view.bodies[0]!.coordinates,
        destination: { galaxy: 1, system: 2, position: 1 },
        leg: 'Returning',
        ships: [{ ship_type: 'SmallCargo', count: '3' }],
        cargo: fleet.intent.cargo,
        due_at: 20000,
        launched_at: 1000,
        duration_ms: 10000,
        paid_fuel: fleet.fuel,
        can_recall: false,
      },
    ]
    expect(occupiedFleetSlots(s)).toBe(1)
    expect(pendingFleetLaunches(s)).toHaveLength(0)
    expect(pendingFleetCargo(s)).toEqual([])
    expect(wealth().total).toEqual({
      metal: '1000',
      crystal: '1000',
      deuterium: '925',
    })
  })
  it('uses one fleet confirmation gate for pending commands, resources, stationed ships and global slots', () => {
    const s = state()
    s.ready = true
    const fleet: S['FleetTerms4'] = {
      intent: {
        origin: 'body',
        destination: {
          type: 'Body',
          id: 'target',
          expected_owner: 'other',
          expected_kind: 'Planet',
        },
        mission: 'Transport',
        ships: [{ owner: 'p', ship_type: 'SmallCargo', count: '3' }],
        cargo: { metal: '300', crystal: '100', deuterium: '50' },
        speed_percent: 100,
      },
      profile_hash: 'profile',
      distance: 1,
      speeds: [],
      duration_ms: 10000,
      fuel: '75',
      capacity: '1000',
      maximum_payload: '925',
      slot_limit: '1',
      terms_hash: 'fleet-hash',
    }
    const command: Command = {
      type: 'World',
      action: {
        type: 'LaunchFleet',
        intent: fleet.intent,
        expected_terms_hash: fleet.terms_hash,
      },
    }
    expect(canSubmitQuote(s, command, fleet)).toBe(true)
    const pending = intent(s, upgrade, quote())
    expect(canSubmitQuote(s, command, fleet)).toBe(true)
    s.view!.bodies[0].amounts.metal = '899'
    expect(canSubmitQuote(s, command, fleet)).toBe(false)
    s.view!.bodies[0].amounts.metal = '1000'
    pending.status = 'rejected'
    expect(canSubmitQuote(s, command, fleet)).toBe(true)
    s.view!.bodies[0].amounts.deuterium = '124'
    expect(canSubmitQuote(s, command, fleet)).toBe(false)
    s.view!.bodies[0].amounts.deuterium = '125'
    expect(canSubmitQuote(s, command, fleet)).toBe(true)
    s.view!.bodies[0].inventories[0].count = '2'
    expect(canSubmitQuote(s, command, fleet)).toBe(false)
    s.view!.bodies[0].inventories[0].count = '3'
    expect(canSubmitQuote(s, command, fleet)).toBe(true)
    const otherFleet = {
      ...fleet,
      intent: { ...fleet.intent, origin: 'other-body' },
    }
    intent(
      s,
      {
        type: 'World',
        action: {
          type: 'LaunchFleet',
          intent: otherFleet.intent,
          expected_terms_hash: otherFleet.terms_hash,
        },
      },
      otherFleet,
    )
    expect(pendingBody(s, 'body')).toBe(false)
    expect(canSubmitQuote(s, command, fleet)).toBe(false)
    s.intents = new Map()
    expect(canSubmitQuote(s, command, fleet)).toBe(false)
    s.attempts = new Map()
    expect(canSubmitQuote(s, command, fleet)).toBe(true)
    if (s.view?.protocol !== 4) throw Error('fixture protocol')
    s.view.missions.fleets = [
      {
        id: 'active-fleet',
        intent: fleet.intent,
        origin: { galaxy: 1, system: 1, position: 1 },
        destination: { galaxy: 1, system: 2, position: 1 },
        leg: 'Returning',
        ships: [{ ship_type: 'SmallCargo', count: '3' }],
        cargo: fleet.intent.cargo,
        due_at: 20000,
        launched_at: 1000,
        duration_ms: 10000,
        paid_fuel: fleet.fuel,
        can_recall: false,
      },
    ]
    expect(canSubmitQuote(s, command, fleet)).toBe(false)
    s.view.missions.fleets = []
    expect(
      canSubmitQuote(s, command, { ...fleet, profile_hash: 'stale-profile' }),
    ).toBe(false)
  })
  it('projects requested production settings and freezes accrual until authoritative rates arrive', () => {
    const s = state(),
      view = s.view as S['BoundView4']
    intent(s, {
      type: 'SetProduction',
      body: 'body',
      expected_settings_revision: '1',
      settings: { ...view.progression.production[0].settings, metal_mine: 0 },
    })
    s.now = 1100
    const projected = projectGameView(s)
    expect(projected?.bodies[0].amounts.metal).toBe('1000')
    expect(
      projected?.protocol === 4 &&
        projected.progression.production[0].settings.metal_mine,
    ).toBe(0)
    expect(snapshotNeedsReceipt(s, { ...view, viewer_revision: '2' })).toBe(
      true,
    )
  })
  it('does not hold snapshots for presence-only work or restored attempts with no optimistic inputs', () => {
    const s = state(),
      next = { ...s.view!, viewer_revision: '2' }
    intent(s, {
      type: 'World',
      action: {
        type: 'RecordForegroundPresence',
        body: 'body',
        cause: 'BodyVisit',
        paired_command_id: null,
      },
    })
    expect(snapshotNeedsReceipt(s, next)).toBe(false)
    intent(s, upgrade, quote())
    s.intents = new Map()
    expect(snapshotNeedsReceipt(s, next)).toBe(false)
  })
  it.each(['Research', 'Manufacture'] as const)(
    'reserves %s payments and exposes pending work across summaries',
    (type) => {
      const s = state(),
        proposal = quote()
      if (type === 'Research') {
        proposal.request = { type, host: 'body', research: 'EnergyTechnology' }
        proposal.terms = {
          type,
          profile_hash: 'profile',
          host: 'body',
          research: 'EnergyTechnology',
          source_level: 0,
          target_level: 1,
          paid: { metal: '100', crystal: '200', deuterium: '300' },
          duration_ms: 10000,
          formula: 'ResearchClassic',
          labs: [],
          effective_lab: '1',
          required_energy: '0',
        }
        const researchAttempt = intent(
          s,
          {
            type: 'StartResearch',
            host: 'body',
            research: 'EnergyTechnology',
            expected_terms_hash: 'hash',
          },
          proposal,
        )
        expect(researchProgress(s)).toMatchObject({
          research: 'EnergyTechnology',
          targetLevel: 1,
          countdown: '10s',
          status: 'Confirming',
          operationId: null,
          canCancel: false,
        })
        researchAttempt.status = 'uncertain'
        expect(researchProgress(s)?.status).toBe('Awaiting confirmation')
        researchAttempt.status = 'rejected'
        expect(researchProgress(s)).toBeNull()
        researchAttempt.status = 'submitting'
      } else {
        proposal.request = {
          type,
          body: 'body',
          item: { kind: 'Ship', id: 'SmallCargo' },
          quantity: '2',
        }
        proposal.terms = {
          type,
          profile_hash: 'profile',
          body: 'body',
          item: { kind: 'Ship', id: 'SmallCargo' },
          quantity: '2',
          paid: { metal: '100', crystal: '200', deuterium: '300' },
          unit_cost: { metal: '50', crystal: '100', deuterium: '150' },
          unit_duration_ms: 10000,
          formula: 'ManufactureClassic',
          facilities: [],
        }
        intent(
          s,
          {
            type: 'StartManufacture',
            body: 'body',
            item: { kind: 'Ship', id: 'SmallCargo' },
            quantity: '2',
            expected_terms_hash: 'hash',
          },
          proposal,
        )
      }
      expect(projectGameView(s)?.bodies[0].amounts).toEqual({
        metal: '900',
        crystal: '800',
        deuterium: '700',
      })
      const work = pendingWork(s, 'body')
      expect(
        type === 'Research'
          ? work.research?.terms.type
          : work.manufacturing[0]?.terms.type,
      ).toBe(type)
      s.attempts.values().next().value!.status = 'rejected'
      expect(pendingWork(s, 'body')).toEqual({
        construction: null,
        research: null,
        manufacturing: [],
      })
    },
  )
  it('never applies a quote to a different body, request, terms hash or universe', () => {
    const s = state(),
      proposal = quote()
    expect(matchesQuote(upgrade, proposal, s.view!)).toBe(true)
    expect(matchesQuote({ ...upgrade, body: 'other' }, proposal, s.view!)).toBe(
      false,
    )
    expect(
      matchesQuote(
        { ...upgrade, expected_terms_hash: 'stale' },
        proposal,
        s.view!,
      ),
    ).toBe(false)
    expect(
      matchesQuote(
        upgrade,
        { ...proposal, binding: { ...proposal.binding, epoch: 'other' } },
        s.view!,
      ),
    ).toBe(false)
    const changedProfile = { ...s.view!, profile_hash: 'other-profile' }
    expect(matchesQuote(upgrade, proposal, changedProfile)).toBe(false)
  })
  it('blocks a fleet when its live origin inventory cannot fulfill the manifest', () => {
    const s = state()
    const command: Command = {
      type: 'World',
      action: {
        type: 'LaunchFleet',
        expected_terms_hash: 'hash',
        intent: {
          origin: 'body',
          destination: {
            type: 'Body',
            id: 'target',
            expected_owner: 'other',
            expected_kind: 'Planet',
          },
          mission: 'Transport',
          ships: [{ owner: 'p', ship_type: 'SmallCargo', count: '11' }],
          cargo: { metal: '0', crystal: '0', deuterium: '0' },
          speed_percent: 100,
        },
      },
    }
    expect(
      canSubmitIntent(s, command, { submittedAt: 1000, baseRevision: '1' }),
    ).toBe(false)
  })
  it('reserves building fields and shows the same pending construction in all work selectors', () => {
    const s = state()
    intent(s, upgrade, quote())
    expect(projectGameView(s)?.bodies[0].fields_reserved).toBe(1)
    expect(pendingWork(s, 'body').construction?.commandId).toBe('command')
  })
})

it('bounds local production at unresolved progress and freezes old-server snapshots conservatively', () => {
  const s = state()
  s.now = 4100
  s.view!.progress = {
    sampled_at: 1000,
    scopes: [],
    minimum_revision_pending: false,
    projection_limit: 1500,
  }
  expect(projectGameView(s)?.bodies[0].amounts.metal).toBe('1500')
  delete s.view!.progress
  expect(projectGameView(s)?.bodies[0].amounts.metal).toBe('1000')
})

it('uses accepted creator references for dependent cancellation and rebases a rejected parent without a false refund', () => {
  const s = state()
  s.view!.progress!.command_references = true
  const parent = intent(s, upgrade, quote())
  expect(pendingConstruction(s, 'body')?.operationId).toBeNull()
  parent.status = 'pending'
  parent.receipt = {
    protocol: 4,
    binding: s.view!.binding,
    command_id: 'command',
    admitted_at: 1000,
    executed_at: null,
    status: 'Pending',
  }
  expect(pendingConstruction(s, 'body')?.operationId).toBe('command')
  expect(buildingProgress(s, 'body')?.canCancel).toBe(true)
  const child: Attempt = {
    envelope: {
      protocol: 4,
      binding: s.view!.binding,
      command_id: 'cancel',
      command: { type: 'CancelConstruction', operation: 'command' },
      presence: null,
    },
    status: 'pending',
    receipt: null,
    reconciled: false,
  }
  const key = attemptKey(s.view!.binding, 'cancel')
  s.attempts.set(key, child)
  s.intents.set(key, {
    submittedAt: 1001,
    baseRevision: '1',
    dependsOn: 'command',
  })
  expect(projectGameView(s)?.bodies[0].amounts.metal).toBe('1000')
  parent.status = 'rejected'
  expect(projectGameView(s)?.bodies[0].amounts.metal).toBe('1000')
  s.view!.progress!.command_references = false
  parent.status = 'pending'
  expect(pendingConstruction(s, 'body')?.operationId).toBeNull()
})

it('does not make an accepted construction block an independent manufacturing order', () => {
  const s = state()
  const parent = intent(s, upgrade, quote())
  parent.status = 'pending'
  expect(
    pendingCommand(s, {
      type: 'StartManufacture',
      body: 'body',
      item: { kind: 'Ship', id: 'SmallCargo' },
      quantity: '1',
      expected_terms_hash: 'terms',
    }),
  ).toBe(false)
  expect(pendingCommand(s, { ...upgrade, building: 'CrystalMine' })).toBe(true)
  expect(pendingCommand(s, { ...upgrade, body: 'second-planet' })).toBe(false)
})

it('allows production changes beside a known upgrade but fences an unknown intent', () => {
  const s = state()
  const parent = intent(s, upgrade, quote())
  parent.status = 'pending'
  const production =
    s.view!.protocol !== 2 ? s.view!.progression.production[0] : null
  if (!production) throw new Error('Production fixture required')
  const command: Command = {
    type: 'SetProduction',
    body: 'body',
    expected_settings_revision: '1',
    settings: { ...production.settings, metal_mine: 50 },
  }
  expect(pendingCommand(s, command)).toBe(false)
  s.intents.clear()
  expect(pendingCommand(s, command)).toBe(true)
  parent.status = 'rejected'
  expect(pendingCommand(s, command)).toBe(false)
})

it('derives due work from confirmed state and the anchored server clock', () => {
  const store = createGameStore()
  expect(nextWorkDelay(store.getState())).toBe(Infinity)
  const view = snapshot()
  store.setState({ view, receivedAt: 20000, now: 20500 })
  expect(nextWorkDelay(store.getState())).toBe(Infinity)
  view.constructions.push({
    id: 'work',
    body: 'body',
    building: 'MetalMine',
    target_level: 2,
    due_at: 3000,
    paid: { metal: '0', crystal: '0', deuterium: '0' },
  })
  expect(nextWorkDelay(store.getState())).toBe(1500)
  store.setState({ now: 22500 })
  expect(nextWorkDelay(store.getState())).toBe(-500)
  view.constructions = []
  expect(nextWorkDelay(store.getState())).toBe(Infinity)
})

describe('galaxy fleet actions', () => {
  const at: S['GalaxyPosition4'] = {
    coordinates: { galaxy: 1, system: 1, position: 2 },
    debris: null,
    body: {
      id: 'target',
      owner: 'enemy',
      kind: 'Planet',
      activity: { type: 'None' },
      inactivity: 'Active',
      vacation: false,
      attack_blocker: null,
      espionage_eligible: true,
    },
  }
  const spyIntent: S['FleetIntent4'] = {
    origin: 'body',
    destination: {
      type: 'Body',
      id: 'target',
      expected_kind: 'Planet',
      expected_owner: 'enemy',
    },
    mission: 'Espionage',
    ships: [{ owner: 'p', ship_type: 'EspionageProbe', count: '1' }],
    cargo: { metal: '0', crystal: '0', deuterium: '0' },
    speed_percent: 100,
  }
  const terms: S['FleetTerms4'] = {
    intent: spyIntent,
    profile_hash: 'profile',
    terms_hash: 'spy-quote',
    distance: 1000,
    speeds: [],
    duration_ms: 30000,
    fuel: '75',
    capacity: '1000',
    maximum_payload: '925',
    slot_limit: '3',
  }
  function spyState() {
    const s = state()
    s.ready = true
    s.binding = s.view!.binding
    const v = s.view as S['BoundView4']
    v.capabilities = [
      { capability: 'Espionage', enabled: true, reason: 'Available' },
    ]
    v.bodies[0].inventories.push({
      item: { kind: 'Ship', id: 'EspionageProbe' },
      count: '2',
    })
    v.missions.fleet_slots = '3'
    return s
  }
  const command = {
    type: 'World',
    action: {
      type: 'LaunchFleet',
      intent: spyIntent,
      expected_terms_hash: terms.terms_hash,
    },
  } as const
  const fleet: S['OwnMission4'] = {
    id: 'fleet',
    intent: spyIntent,
    origin: { galaxy: 1, system: 1, position: 1 },
    destination: at.coordinates,
    leg: 'Outbound',
    ships: [{ ship_type: 'EspionageProbe', count: '1' }],
    cargo: spyIntent.cargo,
    due_at: 31000,
    launched_at: 1000,
    duration_ms: 30000,
    paid_fuel: '75',
    can_recall: true,
  }

  it('does not match a private site to a public body sharing its anchor', () => {
    const s = spyState(),
      v = s.view as S['BoundView4']
    v.missions.fleets = [
      {
        ...structuredClone(fleet),
        intent: {
          ...spyIntent,
          mission: 'Attack',
          destination: {
            type: 'Site',
            selection: { id: 'private-site', expected_revision: '1' },
          },
        },
      },
    ]
    expect(galaxyFlights(s, at)).toEqual([])
  })

  it('marks confirmed outbound fleets at their destination and return legs only at home', () => {
    const s = spyState(),
      v = s.view as S['BoundView4']
    v.missions.fleets = [structuredClone(fleet)]
    expect(galaxyFlights(s, at)).toEqual([
      {
        id: 'fleet',
        bodyKind: 'Planet',
        mission: 'Espionage',
        phase: 'en route',
        dueAt: 31000,
      },
    ])
    expect(
      galaxyFlights(s, { ...at, body: { ...at.body!, id: 'replacement' } }),
    ).toEqual([])
    v.missions.fleets[0].leg = 'Returning'
    v.missions.fleets[0].due_at = 61000
    expect(galaxyFlights(s, at)).toEqual([])
    expect(
      galaxyFlights(s, { ...at, body: { ...at.body!, id: 'body' } }),
    ).toEqual([
      {
        id: 'fleet',
        bodyKind: 'Planet',
        mission: 'Espionage',
        phase: 'returning',
        dueAt: 61000,
      },
    ])
    v.missions.fleets = []
    expect(galaxyFlights(s, at)).toEqual([])
  })

  it('derives uncertain departures and probe reservations, then removes rejected or reconciled overlays', () => {
    const s = spyState()
    const attempt = intent(s, command, terms)
    attempt.status = 'uncertain'
    expect(pendingProbe(s, 'body', 'target')).toBe(true)
    expect(galaxyFlights(s, at)).toEqual([
      {
        id: 'command',
        mission: 'Espionage',
        phase: 'departure pending',
        bodyKind: 'Planet',
        dueAt: null,
      },
    ])
    expect(probeAvailability(s, 'body')).toBeNull()
    s.view!.bodies[0].inventories.at(-1)!.count = '1'
    expect(probeAvailability(s, 'body')).toContain('No espionage probes')
    attempt.status = 'rejected'
    expect(galaxyFlights(s, at)).toEqual([])
    expect(pendingProbe(s, 'body', 'target')).toBe(false)
    expect(probeAvailability(s, 'body')).toBeNull()
    attempt.status = 'committed'
    attempt.reconciled = true
    ;(s.view as S['BoundView4']).missions.fleets = [fleet]
    expect(galaxyFlights(s, at)).toHaveLength(1)
  })

  it('counts both probes at a shared slot through departure, arrival and a return to a moon', () => {
    const s = spyState()
    const view = s.view as S['BoundView4']
    const position = { ...at, moon: { id: 'target-moon', diameter_km: 8000 } }
    const moonIntent: S['FleetIntent4'] = {
      ...spyIntent,
      origin: 'home-moon',
      destination: {
        type: 'Body',
        id: 'target-moon',
        expected_kind: 'Moon',
        expected_owner: 'enemy',
      },
    }
    view.missions.fleets = [structuredClone(fleet)]
    const pending = intent(
      s,
      {
        type: 'World',
        action: { ...command.action, intent: moonIntent },
      },
      { ...terms, intent: moonIntent },
    )
    pending.status = 'uncertain'
    const marker = () =>
      galaxyFlights(s, position).map((f) => [f.id, f.bodyKind, f.phase])
    expect(marker()).toEqual([
      ['fleet', 'Planet', 'en route'],
      ['command', 'Moon', 'departure pending'],
    ])

    pending.status = 'committed'
    pending.reconciled = true
    const moonFleet = { ...fleet, id: 'lunar-flight', intent: moonIntent }
    view.missions.fleets.push(moonFleet)
    expect(marker()).toEqual([
      ['fleet', 'Planet', 'en route'],
      ['lunar-flight', 'Moon', 'en route'],
    ])
    expect(
      galaxyFlights(s, {
        ...position,
        moon: { ...position.moon, id: 'replacement' },
      }),
    ).toHaveLength(1)
    moonFleet.leg = 'Returning'
    expect(marker()).toEqual([['fleet', 'Planet', 'en route']])
    expect(
      galaxyFlights(s, {
        ...at,
        moon: { id: 'home-moon', diameter_km: 8000 },
        body: { ...at.body!, id: 'home-planet' },
      }),
    ).toMatchObject([
      { id: 'lunar-flight', bodyKind: 'Moon', phase: 'returning' },
    ])
  })

  it('matches colonization and debris destinations by complete coordinates', () => {
    const s = spyState(),
      v = s.view as S['BoundView4']
    for (const destination of [
      {
        type: 'EmptyPosition',
        coordinates: at.coordinates,
        slot_revision: '1',
      },
      { type: 'Debris', coordinates: at.coordinates, field_identity: 'debris' },
    ] as S['MissionDestination4'][]) {
      v.missions.fleets = [{ ...fleet, intent: { ...spyIntent, destination } }]
      expect(galaxyFlights(s, at)).toHaveLength(1)
      expect(
        galaxyFlights(s, {
          ...at,
          coordinates: { ...at.coordinates, system: 2 },
        }),
      ).toEqual([])
    }
  })

  const spyGesture = { clickedAt: 10, coordinates: at.coordinates }
  it('sends one probe at full speed with no cargo using the server quote and durable command path', async () => {
    const store = createGameStore()
    store.setState(spyState())
    const world = vi.fn(async () => terms)
    const model = {
      store,
      dispatchClickTime: () => (world.mock.calls.length ? 500 : 10),
      world,
      send: vi.fn(async () => 'command'),
    }
    await sendGalaxyProbe(model, 'body', at.body!, at.coordinates, () => true)
    expect(model.world).toHaveBeenCalledExactlyOnceWith({
      type: 'FleetQuote',
      intent: spyIntent,
    })
    expect(model.send).toHaveBeenCalledExactlyOnceWith(
      command,
      terms,
      spyGesture,
    )
  })

  it('quick espionage preserves a moon target at its parent coordinates', async () => {
    const store = createGameStore()
    store.setState(spyState())
    const moon = { ...at.body!, id: 'moon', kind: 'Moon' as const }
    const moonIntent = {
      ...spyIntent,
      destination: {
        ...spyIntent.destination,
        id: 'moon',
        expected_kind: 'Moon' as const,
      },
    }
    const moonTerms = { ...terms, intent: moonIntent }
    const model = {
      store,
      dispatchClickTime: () => 10,
      world: vi.fn(async () => moonTerms),
      send: vi.fn(async () => 'command'),
    }
    await sendGalaxyProbe(model, 'body', moon, at.coordinates, () => true)
    expect(model.world).toHaveBeenCalledExactlyOnceWith({
      type: 'FleetQuote',
      intent: moonIntent,
    })
    expect(model.send).toHaveBeenCalledExactlyOnceWith(
      {
        type: 'World',
        action: {
          type: 'LaunchFleet',
          intent: moonIntent,
          expected_terms_hash: terms.terms_hash,
        },
      },
      moonTerms,
      spyGesture,
    )
  })

  it('quotes and launches the chosen count and blocks insufficient or invalid counts', async () => {
    const store = createGameStore()
    store.setState(spyState())
    const model = {
      store,
      dispatchClickTime: () => 10,
      world: vi.fn(async () => terms),
      send: vi.fn(async () => 'command'),
    }
    await sendGalaxyProbe(
      model,
      'body',
      at.body!,
      at.coordinates,
      () => true,
      '2',
    )
    expect(model.world.mock.calls[0]).toEqual([
      {
        type: 'FleetQuote',
        intent: {
          ...spyIntent,
          ships: [
            {
              owner: spyIntent.ships[0].owner,
              ship_type: 'EspionageProbe',
              count: '2',
            },
          ],
        },
      },
    ])
    expect(model.send.mock.calls[0]).toEqual([
      {
        type: 'World',
        action: {
          type: 'LaunchFleet',
          intent: {
            ...spyIntent,
            ships: [
              {
                owner: spyIntent.ships[0].owner,
                ship_type: 'EspionageProbe',
                count: '2',
              },
            ],
          },
          expected_terms_hash: terms.terms_hash,
        },
      },
      terms,
      spyGesture,
    ])
    model.world.mockClear()
    model.send.mockClear()
    for (const count of ['3', '9007199254740993', '0', '-1', '1.5']) {
      await expect(
        sendGalaxyProbe(
          model,
          'body',
          at.body!,
          at.coordinates,
          () => true,
          count,
        ),
      ).rejects.toThrow()
    }
    expect(model.world).not.toHaveBeenCalled()
    expect(model.send).not.toHaveBeenCalled()
  })

  it.each(['before', 'during'])(
    'leaves throttled probe feedback to the banner when blocked %s sending',
    async (when) => {
      const store = createGameStore()
      store.setState(spyState())
      store.setState({ rateLimited: when === 'before' })
      const model = {
        store,
        dispatchClickTime: () => 10,
        world: vi.fn(async () => terms),
        send: vi.fn(async () => {
          store.setState({ rateLimited: true })
          return undefined
        }),
      }
      await expect(
        sendGalaxyProbe(model, 'body', at.body!, at.coordinates, () => true),
      ).resolves.toBeUndefined()
      expect(model.send).toHaveBeenCalledTimes(when === 'before' ? 0 : 1)
    },
  )

  it('does not send after navigation or a binding change while quoting', async () => {
    const store = createGameStore()
    store.setState(spyState())
    let current = true
    const model = {
      store,
      dispatchClickTime: () => 10,
      world: vi.fn(async () => {
        current = false
        return terms
      }),
      send: vi.fn(async () => 'command'),
    }
    await sendGalaxyProbe(
      model,
      'body',
      at.body!,
      at.coordinates,
      () => current,
    )
    expect(model.send).not.toHaveBeenCalled()
    current = true
    model.world.mockImplementation(async () => {
      store.setState({
        binding: { ...store.getState().binding!, epoch: 'new' },
      })
      return terms
    })
    await sendGalaxyProbe(model, 'body', at.body!, at.coordinates, () => true)
    expect(model.send).not.toHaveBeenCalled()
  })

  it('blocks absent probes, full slots, duplicate pending probes and failed quotes without sending', async () => {
    const store = createGameStore()
    const s = spyState()
    store.setState(s)
    const model = {
      store,
      dispatchClickTime: () => 10,
      world: vi.fn(async () => terms),
      send: vi.fn(async () => 'command'),
    }
    s.view!.bodies[0].inventories.at(-1)!.count = '0'
    await expect(
      sendGalaxyProbe(model, 'body', at.body!, at.coordinates, () => true),
    ).rejects.toThrow('No espionage probes')
    expect(model.world).not.toHaveBeenCalled()
    s.view!.bodies[0].inventories.at(-1)!.count = '2'
    ;(s.view as S['BoundView4']).missions.fleet_slots = '0'
    await expect(
      sendGalaxyProbe(model, 'body', at.body!, at.coordinates, () => true),
    ).rejects.toThrow('All fleet slots')
    ;(s.view as S['BoundView4']).missions.fleet_slots = '3'
    intent(s, command, terms)
    store.setState(s)
    await sendGalaxyProbe(model, 'body', at.body!, at.coordinates, () => true)
    expect(model.world).not.toHaveBeenCalled()
    store.setState(spyState())
    model.world.mockRejectedValue(new Error('InsufficientResources'))
    await expect(
      sendGalaxyProbe(model, 'body', at.body!, at.coordinates, () => true),
    ).rejects.toThrow('not enough resources')
    expect(model.send).not.toHaveBeenCalled()
  })
})

it('stops extrapolating every resource at a fusion fuel boundary', () => {
  const s = state()
  const view = s.view as S['BoundView4']
  view.progression.production[0].fusion_reactor = {
    energy_supply: '100',
    projection_limit: 1500,
  }
  expect(nextWorkDelay(s)).toBe(500)
  s.now = s.receivedAt + 10_000
  const projected = projectGameView(s)!
  expect(projected.bodies[0].amounts).toEqual({
    metal: '1500',
    crystal: '1250',
    deuterium: '750',
  })
})

it.each([
  { level: 0, setting: 100, deuterium: '100', freezes: false },
  { level: 1, setting: 0, deuterium: '100', freezes: false },
  { level: 1, setting: 100, deuterium: '0', freezes: false },
  { level: 1, setting: 100, deuterium: '100', freezes: true },
])(
  'only fuel-changing payments on active reactors pause extrapolation: %j',
  ({ level, setting, deuterium, freezes }) => {
    const s = state()
    const view = s.view as S['BoundView4']
    view.bodies[0].levels.FusionReactor = level
    const production = view.progression.production[0]
    production.fusion_reactor = { energy_supply: '100', projection_limit: null }
    production.settings.fusion_reactor =
      setting as S['ProductionSettings']['fusion_reactor']
    const q = quote()
    if (q.terms?.type !== 'Building') throw new Error('building fixture')
    q.terms.paid.metal = '100'
    q.terms.paid.deuterium = deuterium
    intent(s, upgrade, q)
    s.now = s.receivedAt + 500
    expect(projectGameView(s)?.bodies[0].amounts.metal).toBe(
      freezes ? '900' : '1400',
    )
  },
)

it('includes only evidenced legacy launch reservations for owned bodies and active bindings', () => {
  const s = state()
  s.view = { ...snapshot(), protocol: 3, capabilities: [] }
  const command: Command = {
    type: 'LaunchTransport',
    origin: 'body',
    target: 'other',
    ships: [{ owner: 'p', ship_type: 'SmallCargo', count: '1' }],
    cargo: { metal: '300', crystal: '100', deuterium: '50' },
    speed_percent: 100,
    expected_terms_hash: 'legacy',
  }
  const launch = intent(s, command, {
    profile_hash: 'profile',
    terms_hash: 'legacy',
    duration: 10000,
    target_level: null,
    cost: { metal: '0', crystal: '0', deuterium: '0' },
    fuel: '75',
    capacity: '1000',
    maximum_payload: '925',
  })
  expect(pendingFleetCargo(s)).toEqual([command.cargo])
  expect(empireTotals(projectGameView(s)!, pendingFleetCargo(s)).total).toEqual(
    { metal: '1000', crystal: '1000', deuterium: '925' },
  )
  s.view.viewer_revision = '2'
  expect(pendingFleetCargo(s)).toEqual([])
  s.view.viewer_revision = '1'
  command.origin = 'foreign'
  expect(pendingFleetCargo(s)).toEqual([])
  command.origin = 'body'
  launch.envelope.binding = { ...launch.envelope.binding, player: 'other' }
  expect(pendingFleetCargo(s)).toEqual([])
})

it('Depot supply uses planetary payment, quote identity, live holdings and the shared budget', () => {
  const view = snapshot()
  view.bodies[0].amounts.deuterium = '10000000000'
  view.holdings = [
    {
      id: 'visitor',
      owner: 'friend',
      target: 'body',
      ships: [{ ship_type: 'LightFighter', count: '1000' }],
      departure_at: 10000,
      can_supply: true,
    },
  ]
  view.depots = [
    {
      body: 'body',
      remaining_budget: '8000000000',
      next_budget_release_at: 6000,
    },
  ]
  const state = createGameStore().getState()
  Object.assign(state, {
    view,
    binding: view.binding,
    ready: true,
    now: 1000,
    receivedAt: 1000,
  })
  const quote: S['DepotSupplyQuote4'] = {
    intent: {
      source_planet: 'body',
      fleet: 'visitor',
      deuterium: '7000000000',
    },
    profile_hash: view.profile_hash,
    terms_hash: 'supply',
    rate_micro_per_hour: '2000000000',
    extension_ms: 12600000,
    departure_at: 12610000,
    remaining_budget: '8000000000',
    available_deuterium: '10000000000',
    next_budget_release_at: 6000,
  }
  const command: Command = {
    type: 'World',
    action: {
      type: 'SupplyHoldingFleet',
      intent: quote.intent,
      expected_terms_hash: quote.terms_hash,
    },
  }
  expect(canSubmitQuote(state, command, quote)).toBe(true)
  const lunar = {
    ...view.bodies[0],
    id: 'moon',
    kind: 'Moon' as const,
    moon: { parent: 'body', created_at: 0 },
  }
  view.bodies.push(lunar)
  view.holdings[0].target = lunar.id
  expect(canSubmitQuote(state, command, quote)).toBe(true)
  lunar.moon.parent = 'unrelated'
  expect(canSubmitQuote(state, command, quote)).toBe(false)
  lunar.moon.parent = 'body'
  view.holdings[0].target = 'body'
  expect(nextWorkDelay(state)).toBe(5000)
  expect(
    matchesQuote(
      command,
      { ...quote, intent: { ...quote.intent, fleet: 'other' } },
      view,
    ),
  ).toBe(false)
  view.depots[0].remaining_budget = '6000000000'
  expect(canSubmitQuote(state, command, quote)).toBe(false)
  view.depots[0].remaining_budget = '8000000000'
  view.holdings[0].can_supply = false
  expect(canSubmitQuote(state, command, quote)).toBe(false)
  view.holdings[0].can_supply = true
  view.bodies[0].amounts.deuterium = '6000000000'
  expect(canSubmitQuote(state, command, quote)).toBe(false)
})

it('requires the current group revision and joining window on a submitted fleet quote', () => {
  const s = state()
  s.ready = true
  const view = s.view as S['BoundView4']
  const destination: S['MissionDestination4'] = {
    type: 'Body',
    id: 'other',
    expected_kind: 'Planet',
    expected_owner: 'enemy',
  }
  view.attack_groups = [
    {
      id: 'group',
      revision: 3,
      initiator: 'p',
      target: destination,
      coordinates: { galaxy: 1, system: 2, position: 8 },
      arrival_at: 20000,
      joining_open: true,
      can_join: true,
      members: [],
    },
  ]
  const q: S['FleetTerms4'] = {
    group_revision: 3,
    intent: {
      attack_group: 'group',
      origin: 'body',
      destination,
      mission: 'Attack',
      ships: [{ owner: 'p', ship_type: 'SmallCargo', count: '1' }],
      cargo: { metal: '0', crystal: '0', deuterium: '0' },
      speed_percent: 100,
    },
    profile_hash: 'profile',
    terms_hash: 'hash',
    duration_ms: 10000,
    distance: 1000,
    speeds: [],
    fuel: '1',
    capacity: '1000',
    maximum_payload: '999',
    slot_limit: '1',
  }
  const command: Command = {
    type: 'World',
    action: {
      type: 'LaunchFleet',
      intent: q.intent,
      expected_terms_hash: q.terms_hash,
    },
  }
  expect(canSubmitQuote(s, command, q)).toBe(true)
  view.attack_groups[0].revision++
  expect(canSubmitQuote(s, command, q)).toBe(false)
  view.attack_groups[0].revision = 3
  view.attack_groups[0].can_join = false
  expect(canSubmitQuote(s, command, q)).toBe(false)
  view.attack_groups[0].can_join = true
  view.attack_groups[0].arrival_at = 1000
  expect(canSubmitQuote(s, command, q)).toBe(false)
})

it('pending jumps reserve only source ships, lock both gates and leave fuel and fleet slots unchanged', () => {
  const s = state()
  const view = s.view as S['BoundView4']
  s.ready = true
  const source = view.bodies[0]
  source.kind = 'Moon'
  source.levels.JumpGate = 1
  source.jump_gate = { ready_at: 0, cooldown_ms: 3600000 }
  const destination = {
    ...structuredClone(source),
    id: 'destination',
    inventories: [],
  }
  view.bodies.push(destination)
  const quote: S['JumpQuote4'] = {
    intent: {
      source: source.id,
      destination: destination.id,
      ships: [{ owner: 'p', ship_type: 'SmallCargo', count: '7' }],
    },
    cooldown_ms: 3600000,
    profile_hash: 'profile',
    terms_hash: 'jump',
  }
  const command: Command = {
    type: 'World',
    action: {
      type: 'JumpShips',
      intent: quote.intent,
      expected_terms_hash: 'jump',
    },
  }
  expect(canSubmitQuote(s, command, quote)).toBe(true)
  const before = structuredClone(source.amounts),
    slots = occupiedFleetSlots(s)
  const attempt = intent(s, command, quote)
  attempt.status = 'uncertain'
  const projected = projectGameView(s)!
  expect(projected.bodies[0].inventories[0].count).toBe('3')
  expect(projected.bodies[1].inventories).toEqual([])
  expect(projected.bodies[0].amounts).toEqual(before)
  expect(occupiedFleetSlots(s)).toBe(slots)
  expect(canSubmitQuote(s, command, quote)).toBe(false)
  attempt.status = 'rejected'
  expect(projectGameView(s)!.bodies[0].inventories[0].count).toBe('10')
  expect(canSubmitQuote(s, command, quote)).toBe(true)
  destination.jump_gate!.ready_at = 2000
  expect(canSubmitQuote(s, command, quote)).toBe(false)
  s.now += 1000
  expect(canSubmitQuote(s, command, quote)).toBe(true)
})

it('keeps reports writable while blocking empire orders until the exclusive server-time deadline', () => {
  const s = state()
  const view = snapshot()
  view.vacation = {
    active: false,
    entered_at: null,
    earliest_exit_at: null,
    blockers: [],
    gameplay_ban_until: 1001,
  }
  s.view = view
  const intent = { submittedAt: 1000, baseRevision: '1' }
  const rename: Command = {
    type: 'World',
    action: { type: 'RenamePlanet', body: 'body', name: 'Colony' },
  }
  expect(nextWorkDelay(s)).toBe(1)
  expect(activeGameplayBanUntil(s)).toBe(1001)
  expect(canSubmitIntent(s, rename, intent)).toBe(false)
  expect(
    canSubmitIntent(
      s,
      {
        type: 'World',
        action: {
          type: 'ArchiveReport',
          report: 'report',
          revoke_share: false,
        },
      },
      intent,
    ),
  ).toBe(true)
  s.now++
  expect(nextWorkDelay(s)).toBe(0)
  expect(activeGameplayBanUntil(s)).toBeNull()
  expect(canSubmitIntent(s, rename, intent)).toBe(true)
  view.sampled_at = 1001
  s.receivedAt = s.now
  expect(nextWorkDelay(s)).toBe(Infinity)
})

it('submits a waiting level with an empty stockpile without reserving resources or fields', () => {
  const s = state()
  s.ready = true
  const view = s.view as S['BoundView4']
  view.bodies[0].amounts = { metal: '0', crystal: '0', deuterium: '0' }
  const proposal = { ...quote(), queue_position: 2 }
  expect(canSubmitQuote(s, upgrade, proposal)).toBe(true)
  intent(s, upgrade, proposal)
  const projected = projectGameView(s)!
  expect(projected.bodies[0].fields_reserved).toBe(0)
  expect(projected.bodies[0].amounts).toEqual(view.bodies[0].amounts)
  expect(pendingConstruction(s, 'body')).toBeNull()
})
