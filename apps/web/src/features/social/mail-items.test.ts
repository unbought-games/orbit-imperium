import { triageReports } from '../report-triage'
import { inboxReadTargets, inboxWork } from './inbox-management'
import { expect, it } from 'vitest'
import { mailItems, matchingMail, reportMailItems } from './mail-items'
import { validateMessagesSearch } from '../../shell/page-search'
const contact = {
  player: 'p',
  username: 'Nova',
  request: null,
  requested_by: null,
  blocked: false,
  accepted: true,
}
it('keeps a thread at its latest message, interleaves circulars and visible reports, and searches recipient-visible text', () => {
  const mailbox = {
    conversations: [
      {
        contact,
        latest: {
          sender: 'me',
          id: 'latest',
          sequence: '2',
          sent_at: 30,
          body: 'Meet at Meridian',
        },
        unread: false,
      },
    ],
    circulars: [
      {
        alliance: 'a',
        alliance_name: 'Scouts',
        alliance_tag: 'S',
        sender: 'p',
        sender_name: 'Nova',
        id: 'c',
        body: 'Fleet recall',
        sent_at: 10,
        read: false,
      },
    ],
  }
  const header = {
    id: 'r',
    kind: 'Delivered',
    observed_at: 20,
    read: false,
    hidden: false,
  }
  const items = mailItems(
    mailbox,
    [header, { ...header, id: 'hidden', hidden: true }],
    'me',
  )
  expect(items.map((i) => i.id)).toEqual(['p', 'r', 'c'])
  expect(items[0]).toMatchObject({
    message: 'latest',
    preview: 'You: Meet at Meridian',
  })
  expect(inboxReadTargets(items)).toEqual({
    reports: ['r'],
    messages: [{ type: 'ReadCircular', circular: 'c' }],
  })
  expect(
    inboxReadTargets(
      mailItems(
        {
          ...mailbox,
          conversations: [{ ...mailbox.conversations[0], unread: true }],
        },
        [],
        'me',
      ),
    ).messages[0],
  ).toEqual({ type: 'Read', player: 'p', message: 'latest' })
  expect(matchingMail(items, 'nOvA', true).map((i) => i.id)).toEqual(['c'])
  expect(matchingMail(items, 'Nova', true, 'Conversations')).toEqual([])
  expect(
    matchingMail(items, '', false, 'Reports').map((item) => item.id),
  ).toEqual(['r'])
  expect(
    matchingMail(items, 'Nova', true, 'Alliance').map((item) => item.id),
  ).toEqual(['c'])
  expect(matchingMail(items, 'MERIDIAN', false).map((i) => i.id)).toEqual(['p'])
})
it('restores stable links to folders and concrete inbox items', () => {
  const report = '00000000-0000-4000-8000-000000000060'
  expect(validateMessagesSearch({ folder: 'Friends' })).toEqual({
    folder: 'Friends',
  })
  expect(validateMessagesSearch({ folder: 'Circulars', report })).toEqual({
    folder: 'Alliance',
    report,
  })
  expect(validateMessagesSearch({ report })).toEqual({ report })
  expect(validateMessagesSearch({ folder: 'unknown' })).toEqual({})
  expect(() => validateMessagesSearch({ report: 'invalid' })).toThrow()
})

it('groups pending applications with circulars and marks only the unread application for this reviewer', () => {
  const mailbox = {
    conversations: [],
    circulars: [
      {
        id: 'c',
        alliance: 's',
        alliance_name: 'Scouts',
        alliance_tag: 'S',
        sender: 'p',
        sender_name: 'Vega',
        body: 'Convoy ready',
        sent_at: 12,
        read: true,
      },
    ],
    applicationNotices: [
      { id: 'a', username: 'Nova', created_at: 13, read: false },
      { id: 'seen', username: 'Luna', created_at: 11, read: true },
    ],
  }
  const items = mailItems(mailbox, [], 'me')
  expect(matchingMail(items, '', false, 'Alliance').map((r) => r.id)).toEqual([
    'a',
    'c',
    'seen',
  ])
  expect(matchingMail(items, 'nova', true).map((r) => r.id)).toEqual(['a'])
  expect(matchingMail(items, '', true, 'Conversations')).toEqual([])
  expect(inboxReadTargets(items).messages).toEqual([
    { type: 'ReadApplication', application: 'a' },
  ])
})

it('sorts all inbox types by date or recorded report values, placing missing observations below zero', () => {
  const social = {
    conversations: [
      {
        contact,
        latest: {
          id: 'msg',
          sender: 'p',
          sequence: '1',
          sent_at: 100,
          body: 'Hello',
        },
        unread: true,
      },
    ],
    circulars: [],
  }
  const reports = [
    {
      id: 'fleet',
      kind: 'Espionage',
      observed_at: 10,
      read: true,
      hidden: false,
      fleet_investment: '9007199254740993',
      defense_investment: '0',
      preview: {
        kind: 'Espionage' as const,
        resources: {
          visibility: 'Known' as const,
          value: { metal: '1', crystal: '1', deuterium: '1' },
        },
      },
    },
    {
      id: 'defense',
      kind: 'Espionage',
      observed_at: 20,
      read: true,
      hidden: false,
      fleet_investment: '9007199254740992',
      defense_investment: '100',
      preview: {
        kind: 'Espionage' as const,
        resources: {
          visibility: 'Known' as const,
          value: { metal: '0', crystal: '12', deuterium: '10' },
        },
      },
    },
  ]
  const order = (sort: 'newest' | 'oldest' | 'total' | 'fleet' | 'defenses') =>
    mailItems(social, reports, 'self', undefined, false, sort).map((r) => r.id)
  expect(order('newest')).toEqual(['p', 'defense', 'fleet'])
  expect(order('oldest')).toEqual(['fleet', 'defense', 'p'])
  expect(order('fleet')).toEqual(['fleet', 'defense', 'p'])
  expect(order('defenses')).toEqual(['defense', 'fleet', 'p'])
  expect(order('total')).toEqual(['defense', 'fleet', 'p'])
})

it('keeps equal-value, same-tick reports in cursor order when another page arrives', () => {
  const row = {
    id: 'b',
    kind: 'Espionage',
    observed_at: 20,
    fleet_investment: '0',
    hidden: false,
    read: true,
  }
  expect(
    mailItems(
      null,
      [row, { ...row, id: 'a' }],
      'self',
      undefined,
      false,
      'fleet',
    ).map((item) => item.id),
  ).toEqual(['b', 'a'])
})

it('shows only ship and defense counts in inbox and archived scan summaries regardless of sort', () => {
  const header = {
    id: 'scan',
    kind: 'Espionage',
    read: true,
    hidden: false,
    observed_at: 10,
    fleet_investment: '192999999999',
    defense_investment: '18000000000',
    preview: {
      kind: 'Espionage' as const,
      fleet: {
        visibility: 'Known' as const,
        value: [
          {
            item: { kind: 'Ship' as const, id: 'SmallCargo' as const },
            count: '47',
          },
          {
            item: { kind: 'Ship' as const, id: 'Cruiser' as const },
            count: '1',
          },
        ],
      },
      defenses: {
        visibility: 'Known' as const,
        value: [
          {
            item: { kind: 'Defense' as const, id: 'RocketLauncher' as const },
            count: '9',
          },
          {
            item: {
              kind: 'Missile' as const,
              id: 'AntiBallisticMissile' as const,
            },
            count: '1',
          },
        ],
      },
    },
  }
  const strength = ['48 ships', '9 defenses']
  const [scan] = reportMailItems([header], 'self')
  expect(scan.facts).toEqual([])
  expect(scan.strength).toEqual(strength)
  for (const sort of ['newest', 'fleet', 'defenses'] as const) {
    expect(
      mailItems(null, [header], 'self', undefined, false, sort)[0],
    ).toMatchObject({ strength })
    expect(
      mailItems(
        null,
        [{ ...header, hidden: true }],
        'self',
        undefined,
        true,
        sort,
      )[0],
    ).toMatchObject({ strength })
  }
  expect(
    reportMailItems([{ ...header, preview: undefined }], 'self')[0].strength,
  ).toEqual([])
})

it('interleaves interviews and printed copy with ordinary mail and addresses each selected delivery by notice ID', () => {
  const common = { sequence: 1, read: false, edition: 'issue-id' }
  const rows = mailItems(
    {
      circulars: [],
      conversations: [],
      pressNotices: [
        {
          ...common,
          id: 'request',
          created_at: 30,
          type: 'Interview',
          interview: 'interview-id',
          byline: 'Tess Vale',
          question: 'Did a freighter arrive?',
          deadline: 60,
          replies: [],
        },
        {
          ...common,
          id: 'story',
          created_at: 10,
          type: 'Clipping',
          clipping: 'clipping-id',
          headline: 'The empty dock',
        },
        {
          ...common,
          id: 'edition',
          created_at: 5,
          type: 'Edition',
          headline: 'The noon edition',
          read: true,
        },
      ],
    },
    [
      {
        id: 'mission',
        kind: 'Delivered',
        observed_at: 20,
        hidden: false,
        read: true,
      },
    ],
    'me',
  )
  expect(rows.map((r) => r.id)).toEqual([
    'request',
    'mission',
    'story',
    'edition',
  ])
  expect(matchingMail(rows, 'Vale', true).map((r) => r.id)).toEqual(['request'])
  expect(matchingMail(rows, 'freighter', true, 'Alliance')).toEqual([])
  expect(inboxWork(rows, 'read').messages).toEqual([
    { type: 'ReadPressNotice', notice: 'request' },
    { type: 'ReadPressNotice', notice: 'story' },
  ])
  for (const operation of ['archive', 'restore'] as const) {
    expect(inboxWork(rows, operation).messages).toEqual(
      ['request', 'story', 'edition'].map((notice) => ({
        type: 'PressNotice',
        notice,
      })),
    )
  }
  const id = '00000000-0000-4000-8000-000000000012'
  expect(validateMessagesSearch({ notice: id, folder: 'Archived' })).toEqual({
    notice: id,
    folder: 'Archived',
  })
  expect(() => validateMessagesSearch({ notice: 'invalid' })).toThrow(
    'invalid notice',
  )
})

it('searches Phalanx titles by the planet and player at scan time, including scans with no movements', () => {
  const coordinates = { galaxy: 1, system: 50, position: 13 }
  const preview = {
    kind: 'Phalanx',
    at: 17,
    cost: '5000000000',
    source: {
      kind: 'Moon',
      body: 'moon',
      coordinates: { ...coordinates, system: 53 },
    },
    target: { kind: 'Planet', body: 'planet', coordinates },
  } as const
  const old = {
    id: 'old',
    kind: 'Phalanx',
    observed_at: 17,
    hidden: false,
    read: true,
    preview,
  }
  const current = {
    ...old,
    id: 'new',
    preview: {
      ...preview,
      target_name: 'Quiet Horizon',
      target_player_name: 'Atlas',
    },
  }
  const items = mailItems(null, [old, current], 'me', { planet: 'Renamed' })
  expect(items.find((item) => item.id === 'new')?.title).toBe(
    'Phalanx scan · Quiet Horizon · Atlas',
  )
  for (const term of [' horizon ', 'ATLAS']) {
    expect(matchingMail(items, term, false).map((item) => item.id)).toEqual([
      'new',
    ])
    expect(
      matchingMail(items, term, false, 'Reports').map((item) => item.id),
    ).toEqual(['new'])
  }
  expect(matchingMail(items, 'Renamed', false)).toEqual([])
  expect(matchingMail(items, '[1:50:13]', false)).toHaveLength(2)
})

it('uses one outgoing title and searches historical scan terms and observed names', () => {
  const row = {
    id: 'old',
    kind: 'Espionage',
    observed_at: 20,
    hidden: false,
    read: true,
  }
  const items = reportMailItems(
    [
      row,
      { ...row, id: 'unnamed', preview: { kind: 'Espionage' } },
      {
        ...row,
        id: 'named',
        preview: {
          kind: 'Espionage',
          target: {
            body: 'target',
            owner: 'owner',
            kind: 'Planet',
            name: 'Copper Horizon',
            coordinates: { galaxy: 1, system: 10, position: 10 },
          },
        },
      },
      {
        ...row,
        id: 'incoming',
        kind: 'SpyContact',
        preview: { kind: 'SpyContact' },
      },
    ],
    'self',
    { owner: 'Vega' },
  )
  expect(items.map((item) => item.title)).toEqual([
    'Espionage report',
    'Espionage report',
    'Espionage report',
    'Espionage contact',
  ])
  for (const term of [
    'copper horizon',
    'Scouted Copper Horizon',
    'vega',
    '[1:10:10]',
  ])
    expect(matchingMail(items, term, false).map((item) => item.id)).toEqual([
      'named',
    ])
  expect(
    matchingMail(items, 'espionage scan', false).map((item) => item.id),
  ).toEqual(['old', 'unnamed'])
})

it.each(['newest', 'oldest'] as const)(
  'preserves server order for reports observed in the same millisecond (%s)',
  (sort) => {
    const row = {
      id: 'a',
      kind: 'Combat',
      observed_at: 10,
      read: false,
      hidden: false,
    }
    const pair = [
      { ...row, kind: sort === 'oldest' ? 'SpyContact' : 'Combat' },
      { ...row, id: 'z', kind: sort === 'oldest' ? 'Combat' : 'SpyContact' },
    ]
    const rows = [
      { ...row, id: 'later', observed_at: 11 },
      ...pair,
      { ...row, id: 'earlier', observed_at: 9 },
    ]
    const ids =
      sort === 'newest'
        ? ['later', 'a', 'z', 'earlier']
        : ['earlier', 'a', 'z', 'later']
    expect(
      mailItems(null, rows, 'self', undefined, false, sort).map(
        (item) => item.id,
      ),
    ).toEqual(ids)
    expect(
      triageReports(rows, sort, false, 'all', false).map((item) => item.id),
    ).toEqual(ids)
  },
)
