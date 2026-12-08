import { progressionFixture } from '../progression/progression-test-fixture'
import { hudToastViews } from './notification-history'
import { describe, expect, it } from 'vitest'
import { bootstrapFixture } from '../../test-support/bootstrap'
import { createGameStore } from '../../client-model/game-store'
import type {
  Attempt,
  BoundReceipt,
  Command,
} from '../../client-model/commands'
import {
  changedHudTargets,
  hasUnreadIntelligence,
  unreadBadgeCount,
  incomingKey,
  noticeContent,
  orbAppearance,
} from './model'
import { occupiedFleetSlots } from '../../client-model/game-projection'
function fixture() {
  const { result } = bootstrapFixture(4)
  if (result.status !== 'authenticated' || result.game.status !== 'ready')
    throw Error('Fixture not ready')
  const view = result.game.snapshot.view
  if (view.protocol !== 4) throw Error('Expected protocol 4')
  return {
    ...createGameStore().getState(),
    binding: view.binding,
    view,
    ready: true,
  }
}
function attempt(
  command: Command,
  status: Attempt['status'] = 'committed',
): Extract<Attempt, { envelope: { protocol: 4 } }> {
  const binding = fixture().binding
  return {
    envelope: {
      protocol: 4,
      binding,
      command_id: 'command',
      presence: null,
      command,
    },
    status,
    receipt: null,
    reconciled: false,
  }
}
describe('live HUD sources', () => {
  it('announces each real committed gameplay transition once, never pending, failed or restored history', () => {
    const before = fixture()
    const action = attempt({
      type: 'StartUpgrade',
      body: 'body',
      building: 'MetalMine',
      expected_terms_hash: 'hash',
    })
    expect(
      changedHudTargets(before, {
        ...before,
        attempts: new Map([['a', action]]),
      }),
    ).toEqual([])
    before.attempts = new Map([['a', { ...action, status: 'submitting' }]])
    for (const status of ['pending', 'uncertain', 'rejected'] as const)
      expect(
        changedHudTargets(before, {
          ...before,
          attempts: new Map([['a', { ...action, status }]]),
        }),
      ).toEqual([])
    const after = { ...before, attempts: new Map([['a', action]]) }
    expect(changedHudTargets(before, after)).toEqual([
      { kind: 'command', id: 'a' },
    ])
    expect(changedHudTargets(after, after)).toEqual([])
    expect(noticeContent(after, { kind: 'command', id: 'a' })?.title).toBe(
      'Construction order accepted',
    )
  })
  it('keeps incoming warnings until server removal, and uses only visible ship intelligence', () => {
    const state = fixture()
    const fleet = {
      sender: 'enemy',
      origin: { galaxy: 1, system: 2, position: 3 },
      target: 'home',
      mission: 'Attack' as const,
      arrival_at: 0,
      ships: { visibility: 'Unknown' as const },
    }
    const before = { ...state, view: structuredClone(state.view) }
    state.view.missions.incoming = [fleet]
    expect(changedHudTargets(before, state)).toEqual([
      { kind: 'incoming', id: incomingKey(fleet) },
    ])
    expect(orbAppearance({ ...state, stale: true }, []).tone).toBe('red')
    expect(
      noticeContent(state, { kind: 'incoming', id: incomingKey(fleet) })
        ?.detail,
    ).toContain('Ship composition unknown')
    state.view.missions.incoming = []
    expect(orbAppearance(state, []).tone).toBe('ice')
  })
  it('hydrates unread silently, then toasts new inbox reports, not historical detail loads', () => {
    const before = fixture()
    const report = {
      id: 'report',
      kind: 'Espionage',
      observed_at: 1,
      hidden: false,
      read: false,
    }
    const first = {
      ...before,
      reportInbox: {
        revision: '1',
        items: ['report'],
        has_more: false,
        next_cursor: null,
        as_of_ms: 1,
      },
      reportHeaders: new Map([['report', { header: report, revision: '1' }]]),
    }
    expect(changedHudTargets(before, first)).toEqual([])
    expect(hasUnreadIntelligence(first)).toBe(true)
    const next = {
      ...first,
      reportHeaders: new Map(first.reportHeaders).set('new', {
        header: { ...report, id: 'new' },
        revision: '2',
      }),
    }
    expect(changedHudTargets(first, next)).toEqual([])
    expect(
      changedHudTargets(first, {
        ...next,
        reportInbox: { ...first.reportInbox, items: ['new', 'report'] },
      }),
    ).toEqual([{ kind: 'report', id: 'new' }])
    const empty = {
      ...before,
      reportInbox: { ...first.reportInbox, items: [] },
    }
    expect(changedHudTargets(empty, first)).toEqual([
      { kind: 'report', id: 'report' },
    ])
  })
  it('treats historical and newly received spy contacts as regular unread intelligence', () => {
    const state = fixture()
    const header = {
      id: 'contact',
      kind: 'SpyContact',
      observed_at: 1,
      read: false,
      hidden: false,
    }
    state.reportHeaders.set(header.id, { header, revision: '1' })
    state.reportInbox = {
      revision: '1',
      items: [header.id],
      has_more: false,
      next_cursor: null,
      as_of_ms: 1,
    }
    expect(orbAppearance(state, [])).toEqual({
      tone: 'champagne',
      icon: 'message',
    })
    expect(unreadBadgeCount(state)).toBe(1)
    const target = { kind: 'report' as const, id: header.id }
    expect(noticeContent(state, target)).toMatchObject({
      tone: 'champagne',
      icon: 'scan',
    })
    expect(orbAppearance(state, [{ ...target, shownAt: state.now }])).toEqual({
      tone: 'champagne',
      icon: 'message',
    })
    for (const dismissed of [
      { read: true, hidden: false },
      { read: false, hidden: true },
    ]) {
      state.reportHeaders.set(header.id, {
        header: { ...header, ...dismissed },
        revision: '2',
      })
      expect(orbAppearance(state, []).tone).toBe('ice')
      expect(unreadBadgeCount(state)).toBe(0)
    }
  })
  it('reserves red for active attacks even when probes arrive later', () => {
    const state = fixture()
    const probe = {
      sender: 'enemy',
      origin: { galaxy: 1, system: 2, position: 3 },
      target: 'home',
      mission: 'Espionage' as const,
      arrival_at: 9000,
      ships: { visibility: 'Unknown' as const },
    }
    state.view.missions.incoming = [probe]
    const target = { kind: 'incoming' as const, id: incomingKey(probe) }
    expect(noticeContent(state, target)).toMatchObject({
      tone: 'champagne',
      icon: 'scan',
    })
    expect(orbAppearance(state, []).tone).toBe('ice')
    const attack = { ...probe, mission: 'Attack' as const }
    state.view.missions.incoming = [attack, probe]
    expect(orbAppearance(state, [])).toEqual({ tone: 'red', icon: 'attack' })
    expect(
      noticeContent(state, { kind: 'incoming', id: incomingKey(attack) })?.tone,
    ).toBe('red')
    state.reportHeaders.set('contact', {
      header: {
        id: 'contact',
        kind: 'SpyContact',
        observed_at: 1,
        read: false,
        hidden: false,
      },
      revision: '1',
    })
    state.reportInbox = {
      revision: '1',
      items: ['contact'],
      has_more: false,
      next_cursor: null,
      as_of_ms: 1,
    }
    state.view.missions.incoming = [probe]
    expect(orbAppearance(state, [])).toEqual({
      tone: 'champagne',
      icon: 'message',
    })
  })
  it('uses authoritative fleet timing and shared slots; never invents an arrival before the snapshot', () => {
    const state = fixture()
    const intent = {
      origin: 'home',
      destination: {
        type: 'EmptyPosition' as const,
        slot_revision: '1',
        coordinates: { galaxy: 1, system: 2, position: 3 },
      },
      mission: 'Colonize' as const,
      ships: [],
      cargo: { metal: '0', crystal: '0', deuterium: '0' },
      speed_percent: 100 as const,
    }
    const a = attempt({
      type: 'World',
      action: { type: 'LaunchFleet', intent, expected_terms_hash: 'hash' },
    })
    state.attempts.set('a', a)
    expect(occupiedFleetSlots(state)).toBe(1)
    expect(
      noticeContent(state, { kind: 'command', id: 'a' })?.deadline,
    ).toBeUndefined()
    const receipt: BoundReceipt = {
      protocol: 4,
      binding: state.binding,
      command_id: 'command',
      status: 'Committed',
      admitted_at: 1,
      executed_at: 1,
      result_ids: ['fleet'],
      minimum_viewer_revision: state.view.viewer_revision,
    }
    state.attempts.set('a', { ...a, receipt, reconciled: true })
    state.view.missions.fleets = [
      {
        id: 'fleet',
        intent,
        origin: { galaxy: 1, system: 1, position: 1 },
        destination: { galaxy: 1, system: 2, position: 3 },
        leg: 'Outbound',
        ships: [],
        cargo: intent.cargo,
        due_at: 9000,
        launched_at: 1000,
        duration_ms: 8000,
        paid_fuel: '0',
        can_recall: true,
      },
    ]
    expect(occupiedFleetSlots(state)).toBe(1)
    expect(noticeContent(state, { kind: 'command', id: 'a' })?.deadline).toBe(
      9000,
    )
  })
})

it('derives a capped unread badge from visible unread intelligence only', () => {
  const state = fixture()
  expect(unreadBadgeCount(state)).toBe(0)
  for (let i = 0; i < 120; i++)
    state.reportHeaders.set(String(i), {
      revision: '1',
      header: {
        id: String(i),
        kind: 'Espionage',
        observed_at: i,
        read: false,
        hidden: false,
      },
    })
  state.reportInbox = {
    revision: '1',
    items: [...state.reportHeaders.keys()],
    has_more: false,
    next_cursor: null,
    as_of_ms: 1,
  }
  expect(unreadBadgeCount(state)).toBe(99)
  for (const [id, entry] of state.reportHeaders)
    state.reportHeaders.set(id, {
      ...entry,
      header: { ...entry.header, read: Number(id) > 1, hidden: id === '0' },
    })
  expect(unreadBadgeCount(state)).toBe(1)
})

it('ignores cached unread reports outside current inbox membership, including stale server alerts', () => {
  const state = fixture()
  state.view.has_unread_reports = true
  state.reportHeaders.set('deleted-elsewhere', {
    revision: '1',
    header: {
      id: 'deleted-elsewhere',
      kind: 'Espionage',
      observed_at: 1,
      read: false,
      hidden: false,
    },
  })
  state.reportInbox = {
    revision: '2',
    items: [],
    has_more: false,
    next_cursor: null,
    as_of_ms: 2,
  }
  expect(unreadBadgeCount(state)).toBe(0)
  expect(hasUnreadIntelligence(state)).toBe(false)
  expect(orbAppearance(state, []).tone).toBe('ice')
})

it('retargets the orb from attack to success to unread to idle using current facts', () => {
  const state = fixture()
  state.mailbox = {
    conversations: [],
    circulars: [
      {
        id: 'mail',
        alliance: 'a',
        alliance_name: 'Alliance',
        alliance_tag: 'TAG',
        sender: 'sender',
        sender_name: 'Nova',
        body: 'hello',
        sent_at: 1,
        read: false,
      },
    ],
  }
  state.attempts.set(
    'build',
    attempt({
      type: 'StartUpgrade',
      body: 'body',
      building: 'MetalMine',
      expected_terms_hash: 'hash',
    }),
  )
  const recent = [{ kind: 'command' as const, id: 'build', shownAt: 0 }]
  state.view.missions.incoming = [
    {
      sender: 'enemy',
      origin: { galaxy: 1, system: 2, position: 3 },
      target: 'home',
      mission: 'Attack',
      arrival_at: 9000,
      ships: { visibility: 'Unknown' },
    },
  ]
  expect(orbAppearance(state, recent)).toEqual({ tone: 'red', icon: 'attack' })
  state.view.missions.incoming = []
  expect(orbAppearance(state, recent)).toEqual({
    tone: 'green',
    icon: 'building',
  })
  expect(orbAppearance(state, [])).toEqual({
    tone: 'champagne',
    icon: 'message',
  })
  state.mailbox.circulars[0].read = true
  expect(orbAppearance(state, [])).toEqual({ tone: 'ice', icon: null })
  expect(orbAppearance(state, [])).toEqual({ tone: 'ice', icon: null })
})

it.each(['research', 'defense'] as const)(
  'a committed %s order publishes the named action and submitted quote to the HUD',
  (kind) => {
    const state = fixture()
    const target = { kind: 'command' as const, id: 'order' }
    const recent = [{ ...target, shownAt: 0 }]
    const { source } = progressionFixture()
    const termsHash = source.terms_hash!
    const item = { kind: 'Defense', id: 'RocketLauncher' } as const
    const paid = { metal: '2000000', crystal: '1000000', deuterium: '0' }
    let command: Command
    if (kind === 'research') {
      source.request = {
        type: 'Research',
        host: 'planet',
        research: 'EnergyTechnology',
      }
      source.terms = {
        ...source.request,
        profile_hash: state.view.profile_hash,
        paid,
        duration_ms: 60000,
        source_level: 1,
        target_level: 2,
        formula: 'ResearchClassic',
        labs: [],
        effective_lab: '10',
        required_energy: '0',
      }
      command = {
        ...source.request,
        type: 'StartResearch',
        expected_terms_hash: termsHash,
      }
    } else {
      source.request = {
        type: 'Manufacture',
        body: 'planet',
        item,
        quantity: '1',
      }
      source.terms = {
        ...source.request,
        profile_hash: state.view.profile_hash,
        paid,
        unit_cost: paid,
        unit_duration_ms: 60000,
        formula: 'ManufactureClassic',
        facilities: [],
      }
      command = {
        ...source.request,
        type: 'StartManufacture',
        expected_terms_hash: termsHash,
      }
    }
    state.attempts.set('order', attempt(command, 'submitting'))
    state.intents.set('order', {
      quote: source,
      baseRevision: '1',
      submittedAt: 0,
    })
    const committed = {
      ...state,
      attempts: new Map([['order', attempt(command)]]),
    }
    expect(changedHudTargets(state, committed)).toEqual([target])
    const [toast] = hudToastViews(committed, recent)
    expect(orbAppearance(committed, recent).tone).toBe('green')
    if (kind === 'research') {
      expect(toast.content).toMatchObject({
        title: 'Research started',
        detail: 'Energy Technology → level 2 · 1m',
      })
    } else {
      expect(toast.content).toMatchObject({
        title: 'Defense order accepted',
        detail: '1 Rocket Launcher · 1m each',
        costs: paid,
      })
    }
  },
)

it.each(['StartUpgrade', 'StartDemolition', 'StartResearch'] as const)(
  'uses the submitted position for the %s receipt after refresh',
  (type) => {
    const state = fixture()
    const { source } = progressionFixture()
    const common = {
      profile_hash: state.view.profile_hash,
      paid: { metal: '0', crystal: '0', deuterium: '0' },
      duration_ms: 60000,
      source_level: 2,
      target_level: type === 'StartDemolition' ? 1 : 3,
      required_energy: '0',
    }
    const expected_terms_hash = source.terms_hash!
    let command: Command
    if (type === 'StartResearch') {
      source.request = {
        type: 'Research',
        host: 'planet',
        research: 'EnergyTechnology',
      }
      source.terms = {
        ...common,
        ...source.request,
        labs: [],
        effective_lab: '3',
        formula: 'ResearchClassic',
      }
      command = { ...source.request, type, expected_terms_hash }
    } else {
      const action = type === 'StartUpgrade' ? 'Upgrade' : 'Demolition'
      const request = {
        type: action,
        body: 'planet',
        building: 'MetalMine',
      } as const
      source.request = request
      source.terms = {
        ...common,
        ...request,
        type: 'Building',
        action,
        facilities: [],
        reserve_fields: 0,
        formula: 'BuildingRedesign2011',
      }
      command = { ...request, type, expected_terms_hash }
    }
    source.queue_position = 3
    state.attempts.set('order', { ...attempt(command), reconciled: true })
    state.intents.set('order', {
      quote: source,
      baseRevision: '1',
      submittedAt: 100,
    })
    const job = {
      StartUpgrade: 'Construction',
      StartDemolition: 'Demolition',
      StartResearch: 'Research',
    }[type]
    const name = type === 'StartResearch' ? 'Energy Technology' : 'Metal Mine'
    const target = { kind: 'command' as const, id: 'order' }
    expect(noticeContent(state, target)).toMatchObject({
      title: job + ' queued',
      detail: `${name} → level ${common.target_level} · Queue position 3`,
    })
    delete source.queue_position
    expect(noticeContent(state, target)).toMatchObject({
      title: job + ' started',
      detail: `${name} → level ${common.target_level} · 1m`,
    })
    state.intents.delete('order')
    expect(noticeContent(state, target)).toMatchObject({
      title: job + ' order accepted',
      detail: name,
    })
  },
)

it('announces a new application once and removes its badge and card when review access ends', () => {
  const before = { ...fixture(), mailbox: { conversations: [], circulars: [] } }
  const notice = {
    id: 'application',
    username: 'New Pilot',
    created_at: 10,
    read: false,
  }
  const after = {
    ...before,
    mailbox: { ...before.mailbox, applicationNotices: [notice] },
  }
  const target = { kind: 'application', id: 'application' } as const
  expect(changedHudTargets(before, after)).toEqual([target])
  expect(
    changedHudTargets(after, { ...after, mailbox: { ...after.mailbox } }),
  ).toEqual([])
  expect(unreadBadgeCount(after)).toBe(unreadBadgeCount(before) + 1)
  expect(noticeContent(after, target)?.detail).toContain('New Pilot')
  expect(noticeContent(before, target)).toBeNull()
})
