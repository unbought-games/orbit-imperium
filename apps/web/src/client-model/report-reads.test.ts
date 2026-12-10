import { expect, it, vi } from 'vitest'
import { Coordinator } from './coordinator'
import { applyInboxWork, inboxWork } from '../features/social/inbox-management'
import { mailItems } from '../features/social/mail-items'
import { gamePort } from '../adapters/http'
import { id, readyFixture } from '../test-support/bootstrap'
import { mergeReportHeaders } from './report-state'
import type { components } from '../contracts'

type Result = components['schemas']['ReportsReadResult']
async function setup() {
  const { session, snapshot } = readyFixture(4)
  const port = gamePort(session.csrf)
  let sequence = 100
  const model = new Coordinator(port, {
    newId: () => id(sequence++),
    monotonicNowMs: () => 0,
    isOnline: () => true,
  })
  await model.initialize(session, snapshot)
  const refresh = vi.spyOn(model, 'refresh').mockResolvedValue()
  const header = (n: number) => ({
    id: id(n),
    kind: 'Espionage',
    observed_at: 1000,
    read: false,
    hidden: false,
    starred: false,
    shared: false,
  })
  model.store.setState({
    reportHeaders: mergeReportHeaders(
      new Map(),
      [header(10), header(11), header(12)],
      '1',
    ),
  })
  return { model, port, refresh, header }
}

it('sends only the displayed selection in one HTTP mutation, including lists over the old 16 KiB limit', async () => {
  const { model, header, refresh } = await setup()
  const shown = Array.from({ length: 5000 }, (_, i) => header(1000 + i))
  const fetcher = vi
    .spyOn(globalThis, 'fetch')
    .mockImplementation(async (url, init) => {
      expect(String(url)).toMatch(/\/reports\/read$/)
      const request = JSON.parse(String(init?.body))
      expect(request.reports).toEqual(shown.map((h) => h.id))
      expect(Buffer.byteLength(String(init?.body))).toBeGreaterThan(16384)
      return new Response(
        JSON.stringify({
          ...request.context,
          viewer_revision: '2',
          items: shown.map((h) => ({ ...h, read: true })),
        }),
      )
    })
  try {
    await model.markReportsRead(shown.map((h) => h.id))
    expect(fetcher).toHaveBeenCalledTimes(1)
    expect(
      model.store.getState().reportHeaders.get(id(1000))?.header.read,
    ).toBe(true)
    expect(model.store.getState().reportHeaders.get(id(10))?.header.read).toBe(
      false,
    )
    expect(model.store.getState().attempts.size).toBe(0)
    expect(refresh).toHaveBeenCalledWith('2')
  } finally {
    fetcher.mockRestore()
  }
})

it('marks a mixed inbox in one HTTP write and leaves a later message unread', async () => {
  const { model, header } = await setup()
  const conversations = Array.from({ length: 50 }, (_, i) => ({
    contact: {
      player: id(100 + i),
      username: 'Peer',
      blocked: false,
      accepted: true,
      request: null,
      requested_by: null,
    },
    latest: {
      id: id(200 + i),
      sender: id(100 + i),
      sequence: '1',
      body: 'Hello',
      sent_at: 1,
    },
    unread: true,
  }))
  const mailbox = {
    conversations,
    circulars: [],
    applicationNotices: [
      { id: id(400), username: 'Applicant', created_at: 2, read: false },
    ],
  }
  const rows = mailItems(
    mailbox,
    [header(10), { ...header(11), read: true }],
    'viewer',
  )
  const newer = {
    ...conversations[0],
    latest: { ...conversations[0].latest, id: id(500), sequence: '2' },
  }
  model.store.setState({
    mailbox: { ...mailbox, conversations: [newer, ...conversations.slice(1)] },
  })
  const fetcher = vi
    .spyOn(globalThis, 'fetch')
    .mockImplementation(async (url, init) => {
      expect(String(url)).toMatch(/\/inbox\/read$/)
      expect(init?.method).toBe('POST')
      const { context, targets } = JSON.parse(String(init?.body))
      expect(targets).toHaveLength(52)
      expect(targets).toEqual(
        expect.arrayContaining([
          ...conversations.map((row) => ({
            type: 'Read',
            player: row.contact.player,
            message: row.latest.id,
          })),
          { type: 'ReadReport', report: id(10) },
          { type: 'ReadApplication', application: id(400) },
        ]),
      )
      return new Response(
        JSON.stringify({
          ...context,
          viewer_revision: '2',
          items: [{ ...header(10), read: true }],
        }),
      )
    })
  try {
    await applyInboxWork(model, inboxWork(rows, 'read'))
    expect(fetcher).toHaveBeenCalledTimes(1)
    expect(
      model.store.getState().mailbox?.conversations.filter((row) => row.unread),
    ).toEqual([newer])
    expect(model.store.getState().mailbox?.applicationNotices?.[0].read).toBe(
      true,
    )
  } finally {
    fetcher.mockRestore()
    model.invalidate()
  }
})

it.each(['archive', 'restore'] as const)(
  'submits a mixed %s in one HTTP write per 500 targets',
  async (action) => {
    const { model, header } = await setup()
    vi.spyOn(model, 'refreshMailbox').mockResolvedValue()
    const conversations = Array.from({ length: 500 }, (_, i) => ({
      contact: {
        player: id(1000 + i),
        username: 'Peer',
        blocked: false,
        accepted: true,
        request: null,
        requested_by: null,
      },
      latest: {
        id: id(2000 + i),
        sender: id(1000 + i),
        sequence: '1',
        body: 'Hello',
        sent_at: 1,
      },
      unread: true,
    }))
    const archived = action === 'restore'
    const rows = mailItems(
      { conversations, circulars: [] },
      [{ ...header(10), hidden: archived }],
      'viewer',
      undefined,
      archived,
    )
    // Leave room for the report in the same write as the displayed conversations.
    const selected = rows.filter((row) => row.id !== id(1000))
    const fetcher = vi
      .spyOn(globalThis, 'fetch')
      .mockImplementation(async (url, init) => {
        expect(String(url)).toMatch(/\/social\/commands$/)
        expect(init?.method).toBe('POST')
        const body = String(init?.body)
        expect(Buffer.byteLength(body)).toBeLessThanOrEqual(64 * 1024)
        const req = JSON.parse(body)
        expect(req.action.type).toBe(archived ? 'RestoreInbox' : 'ArchiveInbox')
        expect(req.action.targets).toHaveLength(500)
        expect(req.action.targets).toEqual(
          expect.arrayContaining([
            { type: 'Report', report: id(10) },
            ...conversations.slice(1).map((row) => ({
              type: 'Conversation',
              player: row.contact.player,
              message: row.latest.id,
            })),
          ]),
        )
        return new Response(
          JSON.stringify({
            command_id: req.command_id,
            message: null,
            viewer_revision: '2',
          }),
        )
      })
    try {
      await applyInboxWork(model, inboxWork(selected, action))
      expect(fetcher).toHaveBeenCalledTimes(1)
    } finally {
      fetcher.mockRestore()
      model.invalidate()
    }
  },
)

it('retains the move ID after a failed folder reload and preserves a later restore on retry', async () => {
  const { model, port, header } = await setup()
  const mailbox = { conversations: [], circulars: [] }
  model.store.setState({ mailbox })
  const receipt = vi.fn<NonNullable<typeof port.socialCommand>>(
    async (_context, request) => ({
      command_id: request.command_id,
      message: null,
      viewer_revision: '2',
    }),
  )
  port.socialCommand = receipt
  const reload = vi
    .spyOn(model, 'refreshMailbox')
    .mockRejectedValueOnce(Error('Folder unavailable'))
  const work = {
    action: 'archive' as const,
    reports: [id(10)],
    messages: [{ type: 'Circular' as const, circular: id(11) }],
    commandId: undefined,
  }
  await expect(applyInboxWork(model, work)).rejects.toThrow(
    'Folder unavailable',
  )
  expect(model.store.getState().mailbox).toBeNull()
  expect(model.store.getState().reportHeaders.get(id(10))?.header.hidden).toBe(
    true,
  )
  expect(work.commandId).toBe(receipt.mock.calls[0][1].command_id)
  model.store.setState(({ reportHeaders }) => ({
    reportHeaders: mergeReportHeaders(reportHeaders, [header(10)], '3'),
  }))
  reload.mockImplementationOnce(async () => {
    model.store.setState({ mailbox })
  })
  await applyInboxWork(model, work)
  expect(receipt.mock.calls.map(([, request]) => request)).toEqual([
    receipt.mock.calls[0][1],
    receipt.mock.calls[0][1],
  ])
  expect(reload.mock.calls).toEqual([[false], [false]])
  expect(model.store.getState().reportHeaders.get(id(10))?.header.hidden).toBe(
    false,
  )
  expect(work.reports).toEqual([])
  model.invalidate()
})

it('applies a delayed read confirmation without replacing newer partial preference receipts', async () => {
  const { model, port, header } = await setup()
  let finish!: (result: Result) => void
  let context!: Result['binding']
  let requestId = ''
  port.markReportsRead = vi.fn<NonNullable<typeof port.markReportsRead>>(
    (request) => {
      context = request.binding
      requestId = request.request_id
      return new Promise((resolve) => {
        finish = resolve
      })
    },
  )
  const pending = model.markReportsRead([id(10), id(10), id(11)])
  expect(model.store.getState().reportHeaders.get(id(10))?.header.read).toBe(
    false,
  )
  model.store.setState({
    reportHeaders: mergeReportHeaders(
      model.store.getState().reportHeaders,
      // A preference receipt spreads the cached, still-unread header before
      // applying its star/archive fields at a newer revision.
      [{ ...header(10), read: false, starred: true, hidden: true }],
      '3',
    ),
  })
  finish({
    binding: context,
    request_id: requestId,
    viewer_revision: '2',
    items: [10, 11].map((n) => ({ ...header(n), read: true })),
  })
  await pending
  expect(
    model.store.getState().reportHeaders.get(id(10))?.header,
  ).toMatchObject({ read: true, starred: true, hidden: true })
  expect(model.store.getState().reportHeaders.get(id(11))?.header.read).toBe(
    true,
  )
  expect(model.store.getState().reportHeaders.get(id(12))?.header.read).toBe(
    false,
  )
})

it.each(['failure', 'missing', 'unread', 'context'] as const)(
  'does not report success or update headers after %s',
  async (mode) => {
    const { model, port, header, refresh } = await setup()
    port.markReportsRead = async (context) => {
      if (mode === 'failure') throw new Error('offline')
      if (mode === 'context') model.store.setState({ ready: false })
      return {
        ...context,
        viewer_revision: '2',
        items:
          mode === 'missing'
            ? []
            : [{ ...header(10), read: mode !== 'unread' }],
      }
    }
    await expect(model.markReportsRead([id(10)])).rejects.toThrow()
    expect(model.store.getState().reportHeaders.get(id(10))?.header.read).toBe(
      false,
    )
    expect(refresh).not.toHaveBeenCalled()
    expect(model.store.getState().attempts.size).toBe(0)
  },
)

it('does not send an empty selection', async () => {
  const { model, port } = await setup()
  port.markReportsRead = vi.fn()
  await model.markReportsRead([])
  expect(port.markReportsRead).not.toHaveBeenCalled()
})

it('requests only the latest recipient-visible target observation, including archives, without marking it read', async () => {
  const { model, header } = await setup()
  const fetcher = vi
    .spyOn(globalThis, 'fetch')
    .mockImplementation(async (_url, init) => {
      const request = JSON.parse(String(init?.body))
      expect(request).toMatchObject({
        cursor: null,
        kind: 'Espionage',
        limit: 1,
        include_hidden: true,
        filter: { target_body: id(20), sort: 'newest' },
      })
      return new Response(
        JSON.stringify({
          protocol: 4,
          ...request.context,
          viewer_revision: '1',
          sampled_at: 1000,
          as_of_ms: 1000,
          data: {
            items: [header(12)],
            next_cursor: null,
            has_more: false,
            as_of_ms: 1000,
          },
        }),
      )
    })
  try {
    expect((await model.latestEspionage(id(20)))?.id).toBe(id(12))
    expect(fetcher).toHaveBeenCalledOnce()
    expect(model.store.getState().attempts.size).toBe(0)
  } finally {
    fetcher.mockRestore()
    model.invalidate()
  }
})
