import { inboxReadTargets } from './mark-inbox-read'
import { expect, it } from 'vitest'
import { mailItems, matchingMail } from './mail-items'
import { validateMessagesSearch } from '../../shell/page-search'
const contact = {
  player: 'p',
  username: 'Nova',
  request: null,
  requested_by: null,
  blocked: false,
  accepted: true,
}
it('keeps a thread at its latest message, interleaves circulars and visible reports, and searches recipient-visible text', () => {
  const mailbox = {
    conversations: [
      {
        contact,
        latest: {
          sender: 'me',
          id: 'latest',
          sequence: '2',
          sent_at: 30,
          body: 'Meet at Meridian',
        },
        unread: false,
      },
    ],
    circulars: [
      {
        alliance: 'a',
        alliance_name: 'Scouts',
        alliance_tag: 'S',
        sender: 'p',
        sender_name: 'Nova',
        id: 'c',
        body: 'Fleet recall',
        sent_at: 10,
        read: false,
      },
    ],
  }
  const header = {
    id: 'r',
    kind: 'Delivered',
    observed_at: 20,
    read: false,
    hidden: false,
  }
  const items = mailItems(
    mailbox,
    [header, { ...header, id: 'hidden', hidden: true }],
    'me',
  )
  expect(items.map((i) => i.id)).toEqual(['p', 'r', 'c'])
  expect(items[0]).toMatchObject({
    message: 'latest',
    preview: 'You: Meet at Meridian',
  })
  expect(inboxReadTargets(items)).toEqual({
    reports: ['r'],
    messages: [{ type: 'ReadCircular', circular: 'c' }],
  })
  expect(
    inboxReadTargets(
      mailItems(
        {
          ...mailbox,
          conversations: [{ ...mailbox.conversations[0], unread: true }],
        },
        [],
        'me',
      ),
    ).messages[0],
  ).toEqual({ type: 'Read', player: 'p', message: 'latest' })
  expect(matchingMail(items, 'nOvA', true).map((i) => i.id)).toEqual(['c'])
  expect(matchingMail(items, 'Nova', true, 'Conversations')).toEqual([])
  expect(
    matchingMail(items, '', false, 'Reports').map((item) => item.id),
  ).toEqual(['r'])
  expect(
    matchingMail(items, 'Nova', true, 'Alliance').map((item) => item.id),
  ).toEqual(['c'])
  expect(matchingMail(items, 'MERIDIAN', false).map((i) => i.id)).toEqual(['p'])
})
it('restores stable links to folders and concrete inbox items', () => {
  const report = '00000000-0000-4000-8000-000000000060'
  expect(validateMessagesSearch({ folder: 'Friends' })).toEqual({
    folder: 'Friends',
  })
  expect(validateMessagesSearch({ folder: 'Circulars', report })).toEqual({
    folder: 'Alliance',
    report,
  })
  expect(validateMessagesSearch({ report })).toEqual({ report })
  expect(validateMessagesSearch({ folder: 'unknown' })).toEqual({})
  expect(() => validateMessagesSearch({ report: 'invalid' })).toThrow()
})

it('groups pending applications with circulars and marks only the unread application for this reviewer', () => {
  const mailbox = {
    conversations: [],
    circulars: [
      {
        id: 'c',
        alliance: 's',
        alliance_name: 'Scouts',
        alliance_tag: 'S',
        sender: 'p',
        sender_name: 'Vega',
        body: 'Convoy ready',
        sent_at: 12,
        read: true,
      },
    ],
    applicationNotices: [
      { id: 'a', username: 'Nova', created_at: 13, read: false },
      { id: 'seen', username: 'Luna', created_at: 11, read: true },
    ],
  }
  const items = mailItems(mailbox, [], 'me')
  expect(matchingMail(items, '', false, 'Alliance').map((r) => r.id)).toEqual([
    'a',
    'c',
    'seen',
  ])
  expect(matchingMail(items, 'nova', true).map((r) => r.id)).toEqual(['a'])
  expect(matchingMail(items, '', true, 'Conversations')).toEqual([])
  expect(inboxReadTargets(items).messages).toEqual([
    { type: 'ReadApplication', application: 'a' },
  ])
})
