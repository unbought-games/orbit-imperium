import type { components } from '../contracts'
import type { SocialAction, SocialQuery, SocialView } from './social'
type S = components['schemas']
export type SocialMailbox = {
  conversations: S['SocialConversation'][]
  pressNotices?: S['PressNotice'][]
  applicationNotices?: S['ApplicationNotice'][]
  circulars: S['SocialCircular'][]
}
type ReadSocial = (query: SocialQuery) => Promise<SocialView | null>
type MailboxPage =
  | 'Conversations'
  | 'Circulars'
  | 'ArchivedConversations'
  | 'ArchivedCirculars'
  | 'PressNotices'

async function readMailboxPage(
  read: ReadSocial,
  type: MailboxPage,
  cursor: string | null,
  archived: boolean,
) {
  if (type === 'PressNotices')
    return read({ type, cursor, limit: 50, archived, unread_only: false })
  if (type === 'Circulars' && cursor === null) {
    try {
      return await read({
        type,
        cursor,
        limit: 50,
        include_application_notices: true,
      })
    } catch (error) {
      // Older servers reject the opt-in field. Keep their existing mail available.
      if (
        !(
          typeof error === 'object' &&
          error &&
          'code' in error &&
          error.code === 'Malformed'
        )
      )
        throw error
    }
  }
  return read({ type, cursor, limit: 50 })
}
/** Read every page: old unread mail must not disappear behind the first page. */
export async function readMailbox(
  read: ReadSocial,
  archived = false,
  newspaperEnabled = false,
): Promise<SocialMailbox> {
  async function pages(type: MailboxPage) {
    const result: SocialView[] = []
    const cursors = new Set<string>()
    let cursor: string | null = null
    do {
      const page = await readMailboxPage(read, type, cursor, archived)
      if (!page) throw new Error('Unable to confirm your inbox. Try again.')
      result.push(page)
      cursor = page.next_cursor
      if (cursor && cursors.has(cursor))
        throw new Error('Inbox pagination changed. Try again.')
      if (cursor) cursors.add(cursor)
    } while (cursor)
    return result
  }
  const [conversations, circulars, press] = await Promise.all([
    pages(archived ? 'ArchivedConversations' : 'Conversations'),
    pages(archived ? 'ArchivedCirculars' : 'Circulars'),
    newspaperEnabled ? pages('PressNotices') : [],
  ])
  return {
    pressNotices: [
      ...new Map(
        press.flatMap((page) => page.press_notices ?? []).map((n) => [n.id, n]),
      ).values(),
    ],
    applicationNotices: circulars[0]?.application_notices ?? [],
    conversations: [
      ...new Map(
        conversations
          .flatMap((page) => page.conversations)
          .map((c) => [c.contact.player, c]),
      ).values(),
    ],
    circulars: [
      ...new Map(
        circulars.flatMap((page) => page.circulars).map((c) => [c.id, c]),
      ).values(),
    ],
  }
}
/** Apply only acknowledged preferences; a read of older mail never hides newer mail. */
export function acceptMailboxAction(
  mailbox: SocialMailbox | null,
  action: SocialAction,
  archived = false,
): SocialMailbox | null {
  if (!mailbox) return null
  if (action.type === 'Read')
    return {
      ...mailbox,
      conversations: mailbox.conversations.map((c) =>
        c.contact.player === action.player && c.latest.id === action.message
          ? { ...c, unread: false }
          : c,
      ),
    }
  if (action.type === 'ReadPressNotice')
    return {
      ...mailbox,
      pressNotices: mailbox.pressNotices?.map((n) =>
        n.id === action.notice ? { ...n, read: true } : n,
      ),
    }
  if (action.type === (archived ? 'RestorePressNotice' : 'HidePressNotice'))
    return {
      ...mailbox,
      pressNotices: mailbox.pressNotices?.filter((n) => n.id !== action.notice),
    }
  if (action.type === 'ReadApplication')
    return {
      ...mailbox,
      applicationNotices: mailbox.applicationNotices?.map((a) =>
        a.id === action.application ? { ...a, read: true } : a,
      ),
    }
  if (action.type === 'ReadCircular')
    return {
      ...mailbox,
      circulars: mailbox.circulars.map((c) =>
        c.id === action.circular ? { ...c, read: true } : c,
      ),
    }
  if (action.type === (archived ? 'RestoreCircular' : 'HideCircular'))
    return {
      ...mailbox,
      circulars: mailbox.circulars.filter((c) => c.id !== action.circular),
    }
  if (
    action.type === (archived ? 'Restore' : 'Hide') ||
    action.type === 'Block'
  )
    return {
      ...mailbox,
      conversations: mailbox.conversations.filter(
        (c) =>
          c.contact.player !== action.player ||
          (action.type !== 'Block' && c.latest.id !== action.message),
      ),
    }
  return mailbox
}

/** Move only the acknowledged row between already-loaded folders. Newer messages win. */
export function updateMailboxFolders(
  state: {
    mailbox: SocialMailbox | null
    archivedMailbox: SocialMailbox | null
  },
  action: SocialAction,
) {
  const next = {
    mailbox: acceptMailboxAction(state.mailbox, action),
    archivedMailbox: acceptMailboxAction(state.archivedMailbox, action, true),
  }
  const restore =
    action.type === 'Restore' ||
    action.type === 'RestoreCircular' ||
    action.type === 'RestorePressNotice'
  const destination = restore ? 'mailbox' : 'archivedMailbox'
  const source = restore ? state.archivedMailbox : state.mailbox
  const folder = next[destination]
  if (!source || !folder) return next
  if (action.type === 'Hide' || action.type === 'Restore') {
    const row = source.conversations.find(
      (c) =>
        c.contact.player === action.player && c.latest.id === action.message,
    )
    const existing = folder.conversations.find(
      (c) => c.contact.player === action.player,
    )
    if (
      row &&
      (!existing ||
        BigInt(existing.latest.sequence) <= BigInt(row.latest.sequence))
    ) {
      next[destination] = {
        ...folder,
        conversations: [
          ...folder.conversations.filter(
            (c) => c.contact.player !== action.player,
          ),
          row,
        ],
      }
    }
  } else if (
    action.type === 'HidePressNotice' ||
    action.type === 'RestorePressNotice'
  ) {
    const row = source.pressNotices?.find((n) => n.id === action.notice)
    if (row)
      next[destination] = {
        ...folder,
        pressNotices: [
          ...(folder.pressNotices ?? []).filter((n) => n.id !== row.id),
          row,
        ],
      }
  } else if (
    action.type === 'HideCircular' ||
    action.type === 'RestoreCircular'
  ) {
    const row = source.circulars.find((c) => c.id === action.circular)
    if (row)
      next[destination] = {
        ...folder,
        circulars: [...folder.circulars.filter((c) => c.id !== row.id), row],
      }
  }
  return next
}

/** Restart an invalidated read internally; preference changes are not inbox failures. */
export async function readStableMailbox(
  read: ReadSocial,
  version: () => number,
  active: () => boolean,
  commit: (mailbox: SocialMailbox) => void,
  archived = false,
  newspaperEnabled: () => boolean = () => false,
): Promise<void> {
  while (active()) {
    const started = version()
    try {
      const mailbox = await readMailbox(
        (query) =>
          active() && started === version()
            ? read(query)
            : Promise.resolve(null),
        archived,
        newspaperEnabled(),
      )
      if (!active()) throw new Error('Unable to confirm your inbox. Try again.')
      if (started === version()) {
        // Publish in the same turn as the version check; a later .then could
        // otherwise overwrite a preference acknowledged between microtasks.
        commit(mailbox)
        return
      }
    } catch (error) {
      if (!active() || started === version()) throw error
    }
  }
  throw new Error('Unable to confirm your inbox. Try again.')
}

/** Accepted read commands are durable facts for this session, including across later stale fetches. */
export function reconcileMailboxReads(
  mailbox: SocialMailbox,
  reads: ReadonlySet<string>,
): SocialMailbox {
  if (!reads.size) return mailbox
  return {
    ...mailbox,
    conversations: mailbox.conversations.map((row) =>
      row.unread && reads.has(`message:${row.contact.player}:${row.latest.id}`)
        ? { ...row, unread: false }
        : row,
    ),
    circulars: mailbox.circulars.map((row) =>
      !row.read && reads.has(`circular:${row.id}`)
        ? { ...row, read: true }
        : row,
    ),
    applicationNotices: mailbox.applicationNotices?.map((row) =>
      !row.read && reads.has(`application:${row.id}`)
        ? { ...row, read: true }
        : row,
    ),
    pressNotices: mailbox.pressNotices?.map((row) =>
      !row.read && reads.has(`press:${row.id}`) ? { ...row, read: true } : row,
    ),
  }
}
