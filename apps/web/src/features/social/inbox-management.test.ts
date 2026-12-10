import { expect, it, vi } from 'vitest'
import { readyFixture } from '../../test-support/bootstrap'
import { createGameStore } from '../../client-model/game-store'
import { mergeReportHeaders } from '../../client-model/report-state'
import {
  applyInboxWork,
  inboxWork,
  mailKey,
  type InboxPort,
} from './inbox-management'
import { mailItems } from './mail-items'

const contact = {
  player: 'peer',
  username: 'Vega',
  blocked: false,
  accepted: true,
  request: null,
  requested_by: null,
}
const thread = {
  contact,
  latest: {
    id: 'first',
    sent_at: 100,
    sender: 'peer',
    body: 'Hi',
    sequence: '1',
  },
  unread: true,
}
const circular = {
  id: 'notice',
  alliance: 'a',
  alliance_name: 'Alliance',
  alliance_tag: 'A',
  sender: 'peer',
  sender_name: 'Vega',
  body: 'Notice',
  sent_at: 90,
  read: false,
}
const report = {
  id: 'r',
  kind: 'Combat',
  observed_at: 20,
  hidden: false,
  read: false,
}
const items = mailItems(
  { conversations: [thread], circulars: [circular] },
  [report, { ...report, id: 'star', starred: true }],
  'viewer',
)
function setup() {
  const { snapshot } = readyFixture(4)
  const store = createGameStore()
  store.setState({
    binding: snapshot.candidate.binding,
    ready: true,
    reportHeaders: mergeReportHeaders(new Map(), [report], '1'),
  })
  let next = 0
  return {
    store,
    binding: snapshot.candidate.binding,
    send: vi.fn(async () => 'accepted'),
    newCommandId: () => String(++next),
    markInboxRead: vi.fn<InboxPort['markInboxRead']>(async () => {}),
    socialCommand: vi.fn<InboxPort['socialCommand']>(async (_) => ({
      command_id: 'ok',
      message: null,
    })),
  }
}
it('selecting an older conversation does not implicitly select a newly received message', () => {
  const [latest] = mailItems(
    {
      conversations: [
        { ...thread, latest: { ...thread.latest, id: 'next', sequence: '2' } },
      ],
      circulars: [],
    },
    [],
    'viewer',
  )
  expect(mailKey(items[0])).not.toBe(mailKey(latest))
})
it.each(['archive', 'restore'] as const)(
  'retries the entire mixed %s with one command ID after a lost reply',
  async (action) => {
    const model = setup()
    const work = inboxWork(
      items.filter((item) => item.id !== 'star'),
      action,
    )
    model.socialCommand.mockRejectedValueOnce(Error('Lost reply'))
    await expect(applyInboxWork(model, work)).rejects.toThrow('Lost reply')
    await applyInboxWork(model, work)
    const request = {
      command_id: '1',
      action: {
        type: action === 'archive' ? 'ArchiveInbox' : 'RestoreInbox',
        targets: [
          { type: 'Conversation', player: 'peer', message: 'first' },
          { type: 'Circular', circular: 'notice' },
          { type: 'Report', report: 'r' },
        ],
      },
    }
    expect(model.socialCommand.mock.calls).toEqual([[request], [request]])
    expect(model.send).not.toHaveBeenCalled()
  },
)

it('resumes a large mixed archive at its first unconfirmed batch', async () => {
  const model = setup()
  const reports = Array.from({ length: 700 }, (_, i) => 'report-' + i)
  const target = {
    type: 'Conversation' as const,
    player: 'peer',
    message: 'shown',
  }
  const work = {
    action: 'archive' as const,
    reports: [...reports],
    messages: [target],
  }
  model.socialCommand
    .mockResolvedValueOnce({ command_id: '1', message: null })
    .mockRejectedValueOnce(Error('Offline'))
  await expect(applyInboxWork(model, work)).rejects.toThrow('Offline')
  await applyInboxWork(model, work)
  const reportTargets = reports.map((report) => ({ type: 'Report', report }))
  const first = {
    command_id: '1',
    action: { type: 'ArchiveInbox', targets: reportTargets.slice(0, 500) },
  }
  const remaining = {
    command_id: '2',
    action: {
      type: 'ArchiveInbox',
      targets: [target, ...reportTargets.slice(500)],
    },
  }
  expect(model.socialCommand.mock.calls).toEqual([
    [first],
    [remaining],
    [remaining],
  ])
  expect(model.send).not.toHaveBeenCalled()
})

it('marks selected unread reports including protected and archived reports without rewriting read items', async () => {
  const model = setup()
  const rows = mailItems(
    null,
    [
      { ...report, hidden: true, starred: true },
      { ...report, id: 'old', read: true, hidden: true },
    ],
    'viewer',
    undefined,
    true,
  )
  await applyInboxWork(model, inboxWork(rows, 'read'))
  expect(model.markInboxRead).toHaveBeenCalledExactlyOnceWith(['r'], [])
})

it('fills the 10,000-target limit across mail types and retries only the unfinished batch', async () => {
  const model = setup()
  const reports = Array.from({ length: 9_999 }, (_, i) => 'report-' + i)
  const first = { type: 'ReadCircular' as const, circular: 'first' }
  const last = { type: 'ReadCircular' as const, circular: 'last' }
  const work = {
    action: 'read' as const,
    reports: [...reports],
    messages: [first, last],
  }
  model.markInboxRead
    .mockResolvedValueOnce()
    .mockRejectedValueOnce(Error('Offline'))
  await expect(applyInboxWork(model, work)).rejects.toThrow('Offline')
  await applyInboxWork(model, work)
  expect(model.markInboxRead.mock.calls).toEqual([
    [reports, [first]],
    [[], [last]],
    [[], [last]],
  ])
})

it.each(['archive', 'restore'] as const)(
  'submits every %s target across bounded foreground envelopes',
  async (action) => {
    const model = setup()
    const ids = Array.from(
      { length: 1100 },
      (_, i) => '00000000-0000-4000-8000-' + String(i).padStart(12, '0'),
    )
    const headers = ids.map((id) => ({
      ...report,
      id,
      hidden: action === 'restore',
    }))
    model.store.setState({
      reportHeaders: mergeReportHeaders(new Map(), headers, '1'),
    })
    const received: string[] = []
    let interrupt = true
    const send: InboxPort['send'] = async (command) => {
      if (
        command.type !== 'World' ||
        command.action.type !== 'SetReportsHidden'
      )
        throw Error('Expected report visibility command')
      const envelope = {
        protocol: 4,
        binding: model.binding,
        command_id: ids[0],
      }
      const body = JSON.stringify({
        presence: {
          ...envelope,
          command_id: ids[1],
          command: {
            type: 'World',
            action: {
              type: 'RecordForegroundPresence',
              cause: 'GameplayGesture',
              body: null,
              paired_command_id: ids[0],
            },
          },
        },
        gameplay: { ...envelope, command },
      })
      expect(new TextEncoder().encode(body).length).toBeLessThanOrEqual(
        16 * 1024,
      )
      if (received.length && interrupt) {
        interrupt = false
        throw Error('Later batch unavailable')
      }
      received.push(...command.action.reports)
      return 'accepted'
    }
    const operation = { action, reports: [...ids], messages: [] }
    await expect(applyInboxWork({ ...model, send }, operation)).rejects.toThrow(
      'Later batch unavailable',
    )
    await applyInboxWork({ ...model, send }, operation)
    expect(received).toEqual(ids)
  },
)

it('allows a pending application to be marked read while archiving only eligible mail', () => {
  const rows = mailItems(
    {
      conversations: [],
      circulars: [circular],
      applicationNotices: [
        { id: 'application', username: 'Vega', created_at: 99, read: false },
      ],
    },
    [],
    'viewer',
  )
  expect(inboxWork(rows, 'archive').messages).toEqual([
    { type: 'Circular', circular: 'notice' },
  ])
  expect(inboxWork(rows, 'read').messages).toEqual([
    { type: 'ReadApplication', application: 'application' },
    { type: 'ReadCircular', circular: 'notice' },
  ])
})
