import { expect, it } from 'vitest'
import { createGameStore } from './game-store'
import { hasUnreadMail, unreadInboxCount } from './inbox-unread'

it('adds unread social items to the report count and preserves its cap', () => {
  const state = createGameStore().getState()
  state.mailbox = {
    conversations: [],
    circulars: [
      {
        id: '1',
        alliance: 'a',
        alliance_name: 'A',
        alliance_tag: 'A',
        sender: 'p',
        sender_name: 'P',
        sent_at: 100,
        body: 'Notice',
        read: false,
      },
    ],
  }
  expect(hasUnreadMail(state)).toBe(true)
  expect(unreadInboxCount(state)).toBe(1)
  state.reportInbox = {
    items: [],
    has_more: false,
    next_cursor: null,
    revision: '1',
    as_of_ms: 100,
    unread_count: 2,
  }
  expect(unreadInboxCount(state)).toBe(3)
  state.reportInbox.unread_count = 99
  expect(unreadInboxCount(state)).toBe(99)
  state.mailbox.circulars[0].read = true
  state.reportInbox.unread_count = 0
  expect(hasUnreadMail(state)).toBe(false)
})
