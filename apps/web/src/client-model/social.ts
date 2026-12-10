import { identityProblem, futureCommand } from './command-window'
import { createStore } from 'zustand/vanilla'
import type { components } from '../contracts'
type S = components['schemas']
export type SocialRequest = Omit<S['SocialCommandRequest'], 'context'>
export type SocialAction = S['SocialAction']
export type InboxSocialRead = Exclude<
  S['InboxReadTarget'],
  { type: 'ReadReport' }
>
export type SocialView = S['SocialView']
export type SocialContact = S['SocialContact']
export type SocialQuery = S['SocialQuery']
export const emptySocialView = (): Pick<
  SocialView,
  | 'conversations'
  | 'messages'
  | 'circulars'
  | 'contacts'
  | 'contact'
  | 'next_cursor'
> => ({
  conversations: [],
  messages: [],
  circulars: [],
  contacts: [],
  contact: null,
  next_cursor: null,
})
const errorText = (e: unknown) =>
  e instanceof Error ? e.message : 'Request failed. Try again.'
const status = (e: unknown) =>
  typeof e === 'object' && e && 'status' in e ? Number(e.status) : 0
export function mergeMessages(
  old: S['SocialMessage'][],
  fresh: S['SocialMessage'][],
) {
  return [...new Map([...old, ...fresh].map((m) => [m.id, m])).values()].sort(
    (a, b) => (BigInt(a.sequence) < BigInt(b.sequence) ? -1 : 1),
  )
}
/** Confirmed read positions override an older inbox observation, never newer mail. */
export function conversationUnread(
  conversation: S['SocialConversation'],
  readPositions: Record<string, string>,
) {
  return (
    conversation.unread &&
    BigInt(conversation.latest.sequence) >
      BigInt(readPositions[conversation.contact.player] ?? '0')
  )
}
export class SocialController {
  readonly store = createStore<{
    readPositions: Record<string, string>
    alliance: S['AllianceDetail'] | null
    list: SocialView | null
    history: SocialView | null
    loading: boolean
    historyRequest: 'latest' | 'older' | 'newer' | null
    olderRequested: boolean
    busy: boolean
    pending: SocialRequest | null
    error: string
    completed: SocialRequest | null
  }>(() => ({
    readPositions: {},
    alliance: null,
    list: null,
    history: null,
    loading: false,
    historyRequest: null,
    olderRequested: false,
    busy: false,
    pending: null,
    error: '',
    completed: null,
  }))
  private generation = 0
  private allianceGeneration = 0
  private listGeneration = 0
  private historyGeneration = 0
  private player: string | null = null
  private expandedList = false
  private queuedNewer: 'poll' | 'retry' | null = null
  private query: SocialQuery = {
    type: 'Conversations',
    cursor: null,
    limit: 30,
  }
  constructor(
    private ports: {
      read: (query: SocialQuery) => Promise<SocialView | null>
      command: (
        request: SocialRequest,
      ) => Promise<S['SocialCommandResult'] | null>
      readAlliance?: () => Promise<S['AllianceDetail'] | null>
      newId: () => string | Promise<string>
    },
  ) {}
  clear() {
    this.generation++
    this.listGeneration++
    this.allianceGeneration++
    this.historyGeneration++
    this.player = null
    this.queuedNewer = null
    this.store.setState({
      readPositions: {},
      alliance: null,
      list: null,
      history: null,
      loading: false,
      historyRequest: null,
      olderRequested: false,
      busy: false,
      pending: null,
      error: '',
      completed: null,
    })
  }
  async list(query: SocialQuery = this.query, append = false, quiet = false) {
    const gen = ++this.listGeneration
    this.expandedList = append
    this.query = { ...query, ...('cursor' in query ? { cursor: null } : {}) }
    this.store.setState({
      loading: !quiet,
      ...(!quiet ? { error: '' } : {}),
      ...(!append && !quiet ? { list: null } : {}),
    })
    try {
      const view = await this.ports.read(query)
      if (gen !== this.listGeneration) return
      if (!view) throw new Error('Messages unavailable. Refresh your session.')
      const old = this.store.getState().list
      this.store.setState({
        loading: false,
        list:
          append && old
            ? {
                ...view,
                conversations: [...old.conversations, ...view.conversations],
                circulars: [...old.circulars, ...view.circulars],
                contacts: [...old.contacts, ...view.contacts],
              }
            : view,
      })
    } catch (e) {
      if (gen === this.listGeneration)
        this.store.setState({ loading: false, error: errorText(e) })
    }
  }
  refreshList() {
    // A known mutation supersedes any older list read, including initial load.
    return this.list(this.query, false, !!this.store.getState().list)
  }
  pollList() {
    if (!this.expandedList && !this.store.getState().loading)
      return this.list(this.query, false, true)
  }
  async loadAlliance() {
    const gen = ++this.allianceGeneration
    try {
      const alliance = await this.ports.readAlliance?.()
      if (gen === this.allianceGeneration)
        this.store.setState({ alliance: alliance ?? null })
    } catch {
      if (gen === this.allianceGeneration)
        this.store.setState({ alliance: null })
    }
  }
  moreList() {
    const cursor = this.store.getState().list?.next_cursor
    if (cursor && 'cursor' in this.query)
      return this.list({ ...this.query, cursor }, true)
  }
  async open(player: string | null) {
    this.player = player
    this.queuedNewer = null
    this.historyGeneration++
    this.store.setState({
      history: null,
      historyRequest: null,
      olderRequested: false,
      error: '',
    })
    if (player) await this.history()
  }
  async history(
    direction: 'latest' | 'older' | 'newer' = 'latest',
    retry = false,
  ) {
    const player = this.player
    if (!player) return
    if (this.store.getState().historyRequest) {
      if (
        direction === 'older' &&
        this.store.getState().historyRequest !== 'older' &&
        this.store.getState().history?.next_cursor
      )
        this.store.setState({ olderRequested: true })
      if (direction === 'newer')
        this.queuedNewer = retry ? 'retry' : (this.queuedNewer ?? 'poll')
      return
    }
    const old = this.store.getState().history
    const before = direction === 'older' ? (old?.next_cursor ?? null) : null
    const after =
      direction === 'newer' ? (old?.messages.at(-1)?.id ?? null) : null
    if (direction === 'older' && !before) return
    const gen = ++this.historyGeneration
    this.store.setState({
      historyRequest: direction,
      ...(direction !== 'newer' ? { error: '' } : {}),
    })
    try {
      const view = await this.ports.read({
        type: 'Messages',
        player,
        before,
        after,
        limit: 50,
      })
      if (gen !== this.historyGeneration) return
      if (!view)
        throw new Error('Conversation unavailable. Refresh your session.')
      const merged =
        direction === 'latest' || !old
          ? view
          : {
              ...view,
              messages: mergeMessages(old.messages, view.messages),
              next_cursor:
                direction === 'newer' ? old.next_cursor : view.next_cursor,
            }
      this.store.setState({
        history: merged,
        historyRequest: null,
        ...(retry && !this.store.getState().pending ? { error: '' } : {}),
      })
      // Drain bounded forward pages in order. Never jump to the newest page and skip a gap.
      if (direction === 'newer' && after && view.next_cursor)
        this.queuedNewer ??= 'poll'
    } catch (e) {
      if (gen === this.historyGeneration)
        this.store.setState({
          historyRequest: null,
          error: errorText(e),
          ...([401, 403, 404].includes(status(e)) ? { history: null } : {}),
        })
    }
    if (gen !== this.historyGeneration) return
    if (this.store.getState().olderRequested) {
      this.store.setState({ olderRequested: false })
      await this.history('older')
    } else if (this.queuedNewer) {
      const retryQueued = this.queuedNewer === 'retry'
      this.queuedNewer = null
      await this.history('newer', retryQueued)
    }
  }
  // Read-position acknowledgements must not disable the composer or replace an
  // uncertain send. This transition is monotonic and safe to retry independently.
  async markRead(player: string, message: string) {
    const gen = this.generation
    const sequence = this.store
      .getState()
      .history?.messages.find((m) => m.id === message)?.sequence
    try {
      const command_id = await this.ports.newId()
      if (gen !== this.generation) return false
      const result = await this.ports.command({
        command_id,
        action: { type: 'Read', player, message },
      })
      if (gen !== this.generation || result === null) return false
      if (sequence)
        this.store.setState((state) => ({
          readPositions: {
            ...state.readPositions,
            [player]:
              BigInt(sequence) > BigInt(state.readPositions[player] ?? '0')
                ? sequence
                : state.readPositions[player],
          },
        }))
      return true
    } catch {
      return false
    }
  }
  async markCircularRead(id: string) {
    const gen = this.generation
    const command_id = await this.ports.newId()
    if (gen !== this.generation) return
    const result = await this.ports.command({
      command_id,
      action: { type: 'ReadCircular', circular: id },
    })
    if (!result || gen !== this.generation)
      throw Error('Circular read receipt was not confirmed')
    this.store.setState(({ list }) =>
      list?.circulars.some((item) => item.id === id && !item.read)
        ? {
            list: {
              ...list,
              circulars: list.circulars.map((item) =>
                item.id === id ? { ...item, read: true } : item,
              ),
            },
          }
        : {},
    )
  }
  async run(action: SocialAction) {
    if (this.store.getState().busy || this.store.getState().pending)
      return false
    const captured = structuredClone(action)
    const generation = this.generation
    let commandId: string
    const id = this.ports.newId()
    if (typeof id === 'string') commandId = id
    else {
      this.store.setState({ busy: true })
      try {
        commandId = await id
      } catch (error) {
        if (generation === this.generation)
          this.store.setState({ busy: false, error: errorText(error) })
        return false
      }
      if (generation !== this.generation) return false
    }
    this.store.setState({
      busy: false,
      pending: {
        command_id: commandId,
        action: captured,
      },
    })
    return this.retry()
  }
  async retry() {
    const { pending, busy } = this.store.getState()
    if (!pending || busy) return false
    const gen = this.generation
    this.store.setState({ busy: true, error: '' })
    try {
      const result = await this.ports.command(pending)
      if (gen !== this.generation) return false
      if (!result) throw new Error('Result unknown. Retry to confirm.')
      this.store.setState({ busy: false, pending: null, completed: pending })
      if (!['Read', 'ReadCircular'].includes(pending.action.type)) {
        await this.list()
        if (this.player) await this.history('newer')
      }
      return true
    } catch (e) {
      if (gen !== this.generation) return false
      const identityError = identityProblem(e)
      if (futureCommand(e)) {
        this.store.setState({ busy: false, error: identityError! })
        return false
      }
      if (identityError) {
        this.store.setState({ busy: false, pending: null })
        await this.list()
        if (this.player) await this.history('newer')
        if (gen === this.generation)
          this.store.setState({ error: identityError })
        return false
      }
      const code = status(e)
      const rejected = code >= 400 && code < 500 && code !== 408 && code !== 429
      this.store.setState({
        busy: false,
        error: errorText(e),
        ...(rejected ? { pending: null } : {}),
      })
      return false
    }
  }
}
