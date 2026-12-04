import { createStore } from 'zustand/vanilla'
import { HttpError } from '../../adapters/http'
import {
  roomKey,
  type chatApi,
  type ChatRoom,
  type ChatRoomSummary,
  type ChatMessage,
} from './chat-api'

type Problem = {
  operation: 'rooms' | 'history' | 'send' | 'read'
  detail: string
}
type State = {
  rooms: ChatRoomSummary[]
  room: ChatRoom | null
  messages: ChatMessage[]
  loading: boolean
  sending: boolean
  problem: Problem | null
  preview: { room: ChatRoom; message: ChatMessage } | null
  draft: string
}

export function createChatSession(
  player: string,
  api: ReturnType<typeof chatApi>,
  newId: () => Promise<string>,
) {
  const store = createStore<State>(() => ({
    rooms: [],
    room: null,
    messages: [],
    loading: false,
    sending: false,
    problem: null,
    preview: null,
    draft: '',
  }))
  const state = store.getState
  const drafts = new Map<string, string>()
  const attempts = new Map<string, { body: string; id: string }>()
  let enabled = false,
    generation = 0,
    selection = 0
  let activeRefresh = false,
    pendingRefresh = false,
    liveRefresh = false
  let previewTimer: ReturnType<typeof setTimeout> | undefined
  let baseline: bigint | null = null
  let currentRead: string | null = null
  function problem(operation: Problem['operation'], error: unknown) {
    store.setState({
      problem: {
        operation,
        detail: error instanceof Error ? error.message : String(error),
      },
    })
  }
  function select(room: ChatRoom | null) {
    selection++
    currentRead = null
    store.setState({
      room,
      messages: [],
      draft: room ? (drafts.get(roomKey(room)) ?? '') : '',
      loading: !!room,
      // A room-list failure still needs Retry after navigation to the list.
      problem: state().problem?.operation === 'rooms' ? state().problem : null,
    })
    if (room) void refresh()
  }
  function setDraft(text: string) {
    const room = state().room
    if (!room) return
    drafts.set(roomKey(room), text)
    store.setState({ draft: text })
  }
  async function refresh(live = false) {
    if (!enabled) return
    pendingRefresh = true
    liveRefresh ||= live
    if (activeRefresh) return
    activeRefresh = true
    try {
      while (enabled && pendingRefresh) {
        pendingRefresh = false
        const notify = liveRefresh,
          turn = generation
        liveRefresh = false
        let operation: Problem['operation'] = 'rooms'
        const selected = selection
        try {
          const { rooms } = await api.query(null)
          if (!enabled || turn !== generation) continue
          let preview = state().preview
          // If a block, room closure, or membership change hides the preview, discard it.
          if (
            preview &&
            !rooms.some(
              (r) =>
                roomKey(r.room) === roomKey(preview!.room) &&
                r.unread > 0 &&
                r.latest?.id === preview!.message.id,
            )
          )
            preview = null
          let highest = baseline ?? 0n
          for (const r of rooms) {
            const m = r.latest
            if (!m) continue
            const n = BigInt(m.sequence)
            if (
              (notify || liveRefresh) &&
              baseline !== null &&
              n > baseline &&
              m.sender !== player &&
              r.unread > 0 &&
              (!preview || n > BigInt(preview.message.sequence))
            )
              preview = { room: r.room, message: m }
            if (n > highest) highest = n
          }
          if (preview && preview.message.id !== state().preview?.message.id) {
            clearTimeout(previewTimer)
            previewTimer = setTimeout(
              () => store.setState({ preview: null }),
              12000,
            )
          }
          baseline = highest
          const p = state().problem
          store.setState({
            rooms,
            preview,
            ...(!state().room ? { loading: false } : {}),
            ...(p?.operation === 'rooms' ? { problem: null } : {}),
          })
          const room = state().room
          if (!room || selection !== selected) continue
          if (
            room.type !== 'Direct' &&
            !rooms.some((r) => roomKey(r.room) === roomKey(room))
          ) {
            select(null)
            continue
          }
          operation = 'history'
          const history = await api.query(room)
          if (!enabled || turn !== generation || selection !== selected)
            continue
          const existing = state().problem
          store.setState({
            messages: history.messages,
            loading: false,
            ...(existing?.operation === 'history' ? { problem: null } : {}),
          })
        } catch (error) {
          if (enabled && turn === generation && selection === selected) {
            const lostAccess =
              error instanceof HttpError &&
              ([401, 403, 404].includes(error.status) ||
                error.code === 'EpochChanged')
            const { preview, room } = state()
            const deniedPreview =
              operation === 'rooms' ||
              (preview && room && roomKey(preview.room) === roomKey(room))
            store.setState({
              loading: false,
              problem: {
                operation,
                detail: error instanceof Error ? error.message : String(error),
              },
              ...(lostAccess ? { messages: [] } : {}),
              ...(lostAccess && deniedPreview ? { preview: null } : {}),
              ...(lostAccess && operation === 'rooms' ? { rooms: [] } : {}),
            })
          }
        }
      }
    } finally {
      activeRefresh = false
    }
  }
  async function send() {
    const { room, draft, sending } = state()
    const body = draft.trim()
    if (!enabled || !room || !body || sending) return
    const key = roomKey(room),
      turn = generation
    store.setState({ sending: true, problem: null })
    try {
      let attempt = attempts.get(key)
      if (!attempt || attempt.body !== body) {
        attempt = { body, id: await newId() }
        attempts.set(key, attempt)
      }
      if (!enabled || turn !== generation) return
      await api.command({ type: 'Send', room, body }, attempt.id)
      attempts.delete(key)
      if (drafts.get(key) === draft) drafts.delete(key)
      if (!enabled || turn !== generation) return
      if (state().room && roomKey(state().room!) === key)
        store.setState({ draft: drafts.get(key) ?? '' })
      await refresh()
    } catch (error) {
      if (
        enabled &&
        turn === generation &&
        state().room &&
        roomKey(state().room!) === key
      )
        problem('send', error)
    } finally {
      if (turn === generation) store.setState({ sending: false })
    }
  }
  async function markRead(through: string) {
    const { room, rooms } = state()
    if (!enabled || !room || currentRead === through) return
    const r = rooms.find((r) => roomKey(r.room) === roomKey(room))
    if (!r || !r.unread || BigInt(through) <= BigInt(r.read_through)) return
    const turn = generation,
      selected = selection
    currentRead = through
    try {
      await api.command({ type: 'Read', room, through }, await newId())
      if (enabled && turn === generation) await refresh()
    } catch (error) {
      if (
        enabled &&
        turn === generation &&
        selection === selected &&
        currentRead === through
      )
        problem('read', error)
    }
  }
  function retry() {
    if (state().problem?.operation === 'send') {
      void send()
      return
    }
    if (state().problem?.operation === 'read' && currentRead) {
      const through = currentRead
      currentRead = null
      store.setState({ problem: null })
      void markRead(through)
    } else void refresh()
  }
  return {
    store,
    refresh,
    select,
    setDraft,
    send,
    markRead,
    retry,
    start() {
      enabled = true
      store.setState({ loading: true })
      void refresh()
    },
    stop() {
      clearTimeout(previewTimer)
      enabled = false
      generation++
      baseline = null
      pendingRefresh = false
      liveRefresh = false
      select(null)
      store.setState({
        sending: false,
        preview: null,
        rooms: [],
        problem: null,
      })
    },
  }
}
