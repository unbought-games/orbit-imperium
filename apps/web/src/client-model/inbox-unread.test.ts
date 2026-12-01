import { expect, it } from 'vitest'
import { createGameStore } from './game-store'
import {
  hasUnreadMail,
  unreadInboxCount,
  mailScopeUnreadCounts,
} from './inbox-unread'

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

it('counts each unread conversation, circular and reviewable application once and uses the server report total', () => {
  const state = createGameStore().getState()
  expect(mailScopeUnreadCounts(state, true)).toEqual({
    Inbox: null,
    Conversations: null,
    Reports: null,
    Alliance: null,
  })
  const circular = {
    id: 'c',
    alliance: 'a',
    alliance_name: 'Alliance',
    alliance_tag: 'A',
    sender: 'p',
    sender_name: 'Pilot',
    body: '',
    sent_at: 1,
    read: false,
  }
  const conversation = {
    contact: {
      player: 'p',
      username: 'Pilot',
      blocked: false,
      accepted: false,
      request: null,
      requested_by: null,
    },
    latest: { id: 'm', body: '', sender: 'p', sequence: '1', sent_at: 1 },
    unread: true,
  }
  state.mailbox = {
    conversations: [conversation],
    circulars: [circular],
    applicationNotices: [
      { id: 'a', username: 'Cadet', created_at: 1, read: false },
    ],
  }
  state.reportInbox = {
    items: [],
    has_more: true,
    next_cursor: 'older',
    revision: '1',
    as_of_ms: 100,
    unread_count: 7,
  }
  expect(mailScopeUnreadCounts(state, true)).toEqual({
    Inbox: 10,
    Conversations: 1,
    Reports: 7,
    Alliance: 2,
  })
  expect(mailScopeUnreadCounts(state, false)).toEqual({
    Inbox: 3,
    Conversations: 1,
    Reports: 0,
    Alliance: 2,
  })
  circular.read = true
  expect(mailScopeUnreadCounts(state, true).Alliance).toBe(1)
  state.reportInbox.unread_count = 99
  expect(mailScopeUnreadCounts(state, true).Inbox).toBe(99)
  delete state.reportInbox.unread_count
  expect(mailScopeUnreadCounts(state, true).Reports).toBeNull()
  state.reportInbox.has_more = false
  expect(mailScopeUnreadCounts(state, true).Reports).toBe(0)
})

it('counts each unread newspaper delivery only in the combined inbox badge', () => {
  const state = createGameStore().getState()
  const letter = {
    id: 'edition',
    type: 'Edition' as const,
    sequence: 1,
    created_at: 1,
    edition: 'e',
    headline: 'Headlines',
    read: false,
  }
  state.mailbox = {
    conversations: [],
    circulars: [],
    pressNotices: [letter, { ...letter, id: 'other', read: true }],
  }
  state.archivedMailbox = {
    conversations: [],
    circulars: [],
    pressNotices: [{ ...letter, id: 'archived' }],
  }
  expect(unreadInboxCount(state)).toBe(1)
  expect(hasUnreadMail(state)).toBe(true)
  expect(mailScopeUnreadCounts(state, false)).toEqual({
    Inbox: 1,
    Alliance: 0,
    Reports: 0,
    Conversations: 0,
  })
  letter.read = true
  expect(hasUnreadMail(state)).toBe(false)
})
