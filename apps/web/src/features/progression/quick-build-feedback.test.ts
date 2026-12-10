import { expect, it } from 'vitest'
import { createGameStore } from '../../client-model/game-store'
import {
  attemptKey,
  type Attempt,
  type BoundView,
} from '../../client-model/commands'
import { progressionFixture } from './progression-test-fixture'
import { quickBuildFeedback } from './quick-build-feedback'

const target = {
  body: 'planet',
  item: { kind: 'Building', id: 'SolarPlant' },
} as const
const binding = { account: 'a', player: 'p', universe: 'u', epoch: 'e' }
const gesture = { key: attemptKey(binding, 'build'), at: 100 }
function fixture(status: Attempt['status'] = 'committed') {
  const state = createGameStore().getState()
  state.now = 100
  state.receivedAt = 100
  const paid = { metal: '0', crystal: '0', deuterium: '0' }
  state.view = {
    protocol: 3,
    binding,
    request_id: 'r',
    viewer_revision: '1',
    sampled_at: 1000,
    as_of_ms: 1000,
    speed: 1,
    profile_hash: 'hash',
    catalog: [],
    capabilities: [],
    research: [],
    reports: [],
    fleets: [],
    destinations: [],
    reports_truncated: false,
    destinations_truncated: false,
    bodies: [
      {
        id: 'planet',
        kind: 'Planet',
        coordinates: { galaxy: 1, system: 1, position: 1 },
        levels: { SolarPlant: 1 },
        amounts: paid,
        capacity: paid,
        fields: 10,
        fields_used: 1,
        fields_reserved: 0,
        energy: { supply: '0', demand: '0', utilization: '0' },
        inventories: [],
      },
    ],
    constructions: [
      {
        id: 'operation',
        body: 'planet',
        building: 'SolarPlant',
        target_level: 2,
        due_at: 61000,
        paid,
      },
    ],
    progression: {
      production: [],
      research_operation: null,
      manufacturing: [],
      limits: { max_active_manufacturing_entries: 256 },
    },
  } as BoundView
  const attempt: Attempt = {
    envelope: {
      protocol: 3,
      binding,
      command_id: 'build',
      command: {
        type: 'StartUpgrade',
        body: 'planet',
        building: 'SolarPlant',
        expected_terms_hash: 'hash',
      },
    },
    status,
    receipt: null,
    reconciled: status === 'committed',
  }
  state.attempts.set(gesture.key, attempt)
  return state
}

function saveBuildIntent(
  state: ReturnType<typeof fixture>,
  queuePosition?: number,
) {
  const { source } = progressionFixture()
  source.binding = binding
  source.terms_hash = 'hash'
  source.request = {
    type: 'Upgrade',
    body: target.body,
    building: target.item.id,
  }
  source.terms = {
    type: 'Building',
    body: target.body,
    building: target.item.id,
    action: 'Upgrade',
    source_level: queuePosition ? 2 : 1,
    target_level: queuePosition ? 3 : 2,
    duration_ms: 60000,
    required_energy: '0',
    reserve_fields: 1,
    profile_hash: 'hash',
    paid: { metal: '0', crystal: '0', deuterium: '0' },
    formula: 'BuildingRedesign2011',
    facilities: [],
  }
  source.queue_position = queuePosition
  state.intents.set(gesture.key, {
    quote: { ...source, protocol: 3 },
    baseRevision: '1',
    submittedAt: 100,
  })
}

it('holds the optimistic check for three seconds even when confirmation arrives immediately', () => {
  const state = fixture()
  expect(quickBuildFeedback(state, target, gesture).phase).toBe('check')
  state.now = 3099
  expect(quickBuildFeedback(state, target, gesture).phase).toBe('check')
  state.now = 3100
  expect(quickBuildFeedback(state, target, gesture).phase).toBe('countdown')
  expect(state.view!.bodies[0].levels.SolarPlant).toBe(1)
})
it('does not replay acknowledgment when revisiting a row or switching planets', () => {
  const state = fixture()
  expect(quickBuildFeedback(state, target, null).phase).toBe('countdown')
  expect(
    quickBuildFeedback(state, { ...target, body: 'moon' }, gesture).phase,
  ).toBe('hammer')
})
it.each(['rejected', 'uncertain'] as const)(
  'replaces the check immediately on %s',
  (status) => {
    const state = fixture(status)
    state.view!.constructions = []
    const feedback = quickBuildFeedback(state, target, gesture)
    expect(feedback.phase).toBe(status === 'rejected' ? 'hammer' : 'uncertain')
    expect(feedback.recoveryId).toBe(status === 'uncertain' ? 'build' : null)
    expect(!!feedback.problem).toBe(status === 'rejected')
  },
)
it('waits for an authoritative completion instead of advancing the level or replaying success', () => {
  const state = fixture()
  state.now = 60100
  expect(quickBuildFeedback(state, target, gesture)).toMatchObject({
    phase: 'pending',
    status: 'Checking completion',
  })
  expect(state.view!.bodies[0].levels.SolarPlant).toBe(1)
  state.view!.constructions = []
  state.view!.bodies[0].levels.SolarPlant = 2
  expect(quickBuildFeedback(state, target, gesture).phase).toBe('hammer')
})

it('keeps late confirmation pending after acknowledgment and changes to countdown only on confirmed work', () => {
  const state = fixture('pending')
  state.view!.constructions = []
  const attempt = state.attempts.get(gesture.key)!
  state.intents.set(gesture.key, {
    quote: {
      profile_hash: 'hash',
      terms_hash: 'hash',
      cost: { metal: '0', crystal: '0', deuterium: '0' },
      duration: 60000,
      target_level: 2,
      fuel: '0',
      capacity: '0',
      maximum_payload: '0',
    },
    baseRevision: '1',
    submittedAt: 100,
  })
  expect(quickBuildFeedback(state, target, gesture).phase).toBe('check')
  state.now = 3100
  expect(quickBuildFeedback(state, target, gesture).phase).toBe('pending')
  state.now = 8100
  expect(quickBuildFeedback(state, target, gesture).phase).toBe('pending')
  state.view!.constructions = fixture().view!.constructions
  state.attempts.set(gesture.key, {
    ...attempt,
    status: 'committed',
    reconciled: true,
  })
  state.intents.clear()
  expect(quickBuildFeedback(state, target, gesture).phase).toBe('countdown')
})

it('shows the confirmed active timer before its immediate start receipt reconciles', () => {
  const state = fixture('committed')
  const attempt = state.attempts.get(gesture.key)!
  if (attempt.envelope.protocol !== 3)
    throw Error('Expected progression envelope')
  state.attempts.set(gesture.key, {
    ...attempt,
    envelope: attempt.envelope,
    reconciled: false,
    receipt: {
      status: 'Committed',
      protocol: 3,
      binding,
      command_id: 'build',
      admitted_at: 100,
      executed_at: 101,
      minimum_viewer_revision: '2',
      result_ids: ['operation'],
    },
  })
  saveBuildIntent(state)
  state.now = 3100
  expect(quickBuildFeedback(state, target, gesture, true)).toMatchObject({
    phase: 'countdown',
    status: 'In progress',
    work: { targetLevel: 2, countdown: '57s' },
  })
})

it('recovers the pending queue action from its original inspection when revisiting the tile', () => {
  const state = fixture('pending')
  saveBuildIntent(state, 2)
  expect(quickBuildFeedback(state, target, null, true)).toMatchObject({
    phase: 'pending',
    status: 'Confirming queued order',
  })
})

it('keeps a restored unresolved order pending when its original quote is missing', () => {
  const state = fixture('pending')
  expect(quickBuildFeedback(state, target, null, true)).toMatchObject({
    phase: 'pending',
    status: 'Checking order status',
  })
})

it('offers the next level on the active building only when its queue inspection allows it', () => {
  const state = fixture()
  expect(quickBuildFeedback(state, target, null, true)).toMatchObject({
    phase: 'hammer',
    work: { targetLevel: 2, status: 'In progress' },
  })
  // A full queue, depth one or a not-yet-delivered quote keeps the active timer.
  expect(quickBuildFeedback(state, target, null, false).phase).toBe('countdown')
})

it('keeps an unresolved queued command separate from the active level', () => {
  const state = fixture('pending')
  saveBuildIntent(state, 2)
  expect(quickBuildFeedback(state, target, gesture, true)).toMatchObject({
    phase: 'check',
    status: 'Confirming queued order',
  })
  state.now += 3000
  expect(quickBuildFeedback(state, target, gesture, true)).toMatchObject({
    phase: 'pending',
    status: 'Confirming queued order',
  })
  const attempt = state.attempts.get(gesture.key)!
  state.attempts.set(gesture.key, { ...attempt, status: 'uncertain' })
  expect(quickBuildFeedback(state, target, gesture, true)).toMatchObject({
    phase: 'uncertain',
    recoveryId: 'build',
  })
})

it('holds a committed queued acknowledgment until the next action can replace it', () => {
  const state = fixture()
  saveBuildIntent(state, 2)
  expect(quickBuildFeedback(state, target, gesture, true)).toMatchObject({
    phase: 'check',
    status: 'Construction queued',
  })
  state.now += 3000
  expect(quickBuildFeedback(state, target, gesture, true).phase).toBe('hammer')
})
