import type { GameState } from './game-store'
import { hasUnreadReports, unreadReportCount } from './report-state'

export function unreadNewspaperCount(state: GameState) {
  return (
    state.mailbox?.pressNotices?.filter((notice) => !notice.read).length ?? 0
  )
}

function socialUnread(state: GameState) {
  const mailbox = state.mailbox
  const conversations =
    mailbox?.conversations.filter((c) => c.unread).length ?? 0
  const alliance =
    (mailbox?.applicationNotices?.filter((a) => !a.read).length ?? 0) +
    (mailbox?.circulars.filter((c) => !c.read).length ?? 0)
  const newspaper = unreadNewspaperCount(state)
  return { conversations, alliance, newspaper }
}

export function unreadInboxCount(state: GameState) {
  const { conversations, alliance, newspaper } = socialUnread(state)
  return Math.min(
    99,
    unreadReportCount(state) + conversations + alliance + newspaper,
  )
}

/** Folder counts cover the full inbox, independently of its visible search and pages. */
export function mailScopeUnreadCounts(
  state: GameState,
  reportsAvailable: boolean,
) {
  const { conversations, alliance, newspaper } = socialUnread(state)
  const inbox = state.reportInbox
  const reportCount = reportsAvailable ? unreadReportCount(state) : 0
  // Older servers can return a partial page without a total. Only the cap is
  // certain until the last page (or a counted response) arrives.
  const reports =
    !reportsAvailable ||
    reportCount >= 99 ||
    (inbox && (inbox.unread_count !== undefined || !inbox.has_more))
      ? reportCount
      : null
  const knownTotal = reportCount + conversations + alliance + newspaper
  return {
    Inbox:
      knownTotal >= 99
        ? 99
        : state.mailbox && reports !== null
          ? knownTotal
          : null,
    Conversations: state.mailbox ? Math.min(99, conversations) : null,
    Reports: reports,
    Alliance: state.mailbox ? Math.min(99, alliance) : null,
  }
}
export function hasUnreadMail(state: GameState) {
  const { conversations, alliance, newspaper } = socialUnread(state)
  return hasUnreadReports(state) || conversations + alliance + newspaper > 0
}
