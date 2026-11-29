import type { GameState } from './game-store'
import { hasUnreadReports, unreadReportCount } from './report-state'

function socialUnread(state: GameState) {
  return (
    (state.mailbox?.conversations.filter((c) => c.unread).length ?? 0) +
    (state.mailbox?.applicationNotices?.filter((a) => !a.read).length ?? 0) +
    (state.mailbox?.circulars.filter((c) => !c.read).length ?? 0)
  )
}
export function unreadInboxCount(state: GameState) {
  return Math.min(99, unreadReportCount(state) + socialUnread(state))
}
export function hasUnreadMail(state: GameState) {
  return hasUnreadReports(state) || socialUnread(state) > 0
}
