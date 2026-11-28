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
    matchingMail(items, 'Nova', true, 'Circulars').map((item) => item.id),
  ).toEqual(['c'])
  expect(matchingMail(items, 'MERIDIAN', false).map((i) => i.id)).toEqual(['p'])
})
it('restores stable links to folders and concrete inbox items', () => {
  const report = '00000000-0000-4000-8000-000000000060'
  expect(validateMessagesSearch({ folder: 'Friends' })).toEqual({
    folder: 'Friends',
  })
  expect(validateMessagesSearch({ report })).toEqual({ report })
  expect(validateMessagesSearch({ folder: 'unknown' })).toEqual({})
  expect(() => validateMessagesSearch({ report: 'invalid' })).toThrow()
})
