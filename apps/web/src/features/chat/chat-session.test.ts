import { expect, it, vi } from 'vitest'
import { HttpError } from '../../adapters/http'
import { createChatSession } from './chat-session'
import type {
  ChatMessage,
  ChatRoom,
  ChatRoomSummary,
  ChatView,
} from './chat-api'
const global: ChatRoom = { type: 'Global' },
  direct: ChatRoom = { type: 'Direct', player: 'other' }
function message(n: number): ChatMessage {
  return {
    id: String(n),
    sequence: String(n),
    body: 'hello',
    sent_at: n,
    sender: 'other',
    sender_name: 'Mira',
  }
}
function setup() {
  let latest = message(1)
  const result = (room: ChatRoom | null): ChatView => ({
    binding: { universe: 'u', player: 'me', account: 'a', epoch: 'e' },
    request_id: 'r',
    messages: room ? [latest] : [],
    rooms: [
      {
        room: global,
        label: 'Global',
        unread: 1,
        read_through: '0',
        latest,
      } satisfies ChatRoomSummary,
    ],
  })
  const query = vi.fn(async (room: ChatRoom | null) => result(room))
  const command = vi.fn(async () => {})
  let id = 0
  const session = createChatSession('me', { query, command }, async () =>
    String(++id),
  )
  return {
    session,
    command,
    query,
    result,
    setLatest: (n: number) => {
      latest = message(n)
    },
  }
}
it('keeps login backlog quiet and surfaces new live messages when the orb is closed', async () => {
  const f = setup()
  f.session.start()
  await vi.waitFor(() =>
    expect(f.session.store.getState().rooms).toHaveLength(1),
  )
  expect(f.session.store.getState().preview).toBeNull()
  f.setLatest(2)
  await f.session.refresh(true)
  expect(f.session.store.getState().preview?.message.id).toBe('2')
  f.session.stop()
})
it('retries an uncertain send with one identity and preserves a different room draft', async () => {
  const f = setup()
  f.session.start()
  f.session.select(global)
  f.session.setDraft('One')
  f.command.mockRejectedValueOnce(Error('Disconnected'))
  await f.session.send()
  expect(f.session.store.getState()).toMatchObject({
    draft: 'One',
    problem: { operation: 'send' },
  })
  f.session.select(direct)
  f.session.setDraft('Private')
  f.session.select(global)
  await f.session.send()
  expect(f.command.mock.calls).toEqual([
    [{ type: 'Send', room: global, body: 'One' }, '1'],
    [{ type: 'Send', room: global, body: 'One' }, '1'],
  ])
  f.session.select(direct)
  expect(f.session.store.getState().draft).toBe('Private')
  f.session.stop()
})
it('discards late history after switching recipients', async () => {
  const f = setup()
  let release!: (view: ChatView) => void
  const held = new Promise<ChatView>((resolve) => {
    release = resolve
  })
  let history = false
  f.query.mockImplementation(async (room) => {
    if (room?.type === 'Global') {
      history = true
      return held
    }
    return { ...f.result(room), messages: [] }
  })
  f.session.start()
  f.session.select(global)
  await vi.waitFor(() => expect(history).toBe(true))
  f.session.select(direct)
  release(f.result(global))
  await vi.waitFor(() => expect(f.session.store.getState().loading).toBe(false))
  expect(f.session.store.getState().messages).toEqual([])
  f.session.stop()
})

it('retains the open transcript during an outage and drops it when history access is revoked', async () => {
  const f = setup()
  f.session.start()
  f.session.select(global)
  await vi.waitFor(() =>
    expect(f.session.store.getState().messages).toEqual([message(1)]),
  )
  let failure = new HttpError(503, 'Unavailable')
  f.query.mockImplementation(async (room) => {
    if (room) throw failure
    return f.result(null)
  })
  await f.session.refresh(true)
  expect(f.session.store.getState()).toMatchObject({
    messages: [message(1)],
    problem: { operation: 'history' },
  })
  failure = new HttpError(403, 'Forbidden')
  await f.session.refresh(true)
  expect(f.session.store.getState().messages).toEqual([])
  f.query.mockImplementation(async (room) => f.result(room))
  f.setLatest(2)
  await f.session.refresh()
  expect(f.session.store.getState()).toMatchObject({
    messages: [message(2)],
    problem: null,
  })
  f.session.stop()
})
