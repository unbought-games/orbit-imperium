import { expect, it } from 'vitest'
import {
  acceptMailboxAction,
  readMailbox,
  updateMailboxFolders,
} from './social-mailbox'
import { emptySocialView, type SocialQuery } from './social'
const contact = {
  player: 'peer',
  username: 'Nova',
  blocked: false,
  request: null,
  requested_by: null,
  accepted: false,
}
const latest = {
  id: 'message',
  sequence: '10',
  sender: 'peer',
  body: 'Hello',
  sent_at: 10,
}
const mailbox = {
  conversations: [{ contact, latest, unread: true }],
  circulars: [],
}
it('does not clear newer mail when an older message was read; successful latest reads clear it', () => {
  expect(
    acceptMailboxAction(mailbox, {
      type: 'Read',
      player: 'peer',
      message: 'older',
    })?.conversations[0].unread,
  ).toBe(true)
  expect(
    acceptMailboxAction(mailbox, {
      type: 'Read',
      player: 'peer',
      message: 'message',
    })?.conversations[0].unread,
  ).toBe(false)
})
it('fetches unread conversations beyond the first page and rejects broken cursors', async () => {
  const base = {
    ...emptySocialView(),
    binding: { account: 'a', player: 'p', universe: 'u', epoch: 'e' },
    request_id: 'request',
  }
  const result = await readMailbox(async (q) =>
    q.type === 'Conversations'
      ? {
          ...base,
          conversations: q.cursor ? mailbox.conversations : [],
          next_cursor: q.cursor ? null : 'next',
        }
      : base,
  )
  expect(result.conversations).toHaveLength(1)
  await expect(
    readMailbox(async () => ({ ...base, next_cursor: 'loop' })),
  ).rejects.toThrow('pagination')
})

it('keeps circulars available when an older server rejects application notices', async () => {
  const base = {
    ...emptySocialView(),
    binding: { account: 'a', player: 'p', universe: 'u', epoch: 'e' },
    request_id: 'r',
  }
  const queries: string[] = []
  const inbox = await readMailbox(async (query) => {
    if (query.type === 'Circulars') {
      queries.push(query.include_application_notices ? 'notices' : 'legacy')
      if (query.include_application_notices) throw { code: 'Malformed' }
    }
    return base
  })
  expect(queries).toEqual(['notices', 'legacy'])
  expect(inbox.applicationNotices).toEqual([])
})

it('acknowledges only the opened application when several are pending for the reviewer', () => {
  const inbox = {
    ...mailbox,
    applicationNotices: [
      { id: 'first', username: 'Nova', created_at: 1, read: false },
      { id: 'second', username: 'Luna', created_at: 2, read: false },
    ],
  }
  const updated = acceptMailboxAction(inbox, {
    type: 'ReadApplication',
    application: 'second',
  })
  expect(updated?.applicationNotices?.map((n) => [n.id, n.read])).toEqual([
    ['first', false],
    ['second', true],
  ])
})

it('reads all enabled press notice pages in the requested folder and deduplicates a repeated notice', async () => {
  const base = {
    ...emptySocialView(),
    binding: { account: 'a', player: 'p', universe: 'u', epoch: 'e' },
    request_id: 'r',
  }
  const notice = {
    type: 'Edition' as const,
    id: 'new',
    read: false,
    sequence: 5,
    created_at: 10,
    edition: 'issue',
    headline: 'Evening edition',
  }
  const reads: SocialQuery[] = []
  const read = async (query: SocialQuery) => {
    reads.push(query)
    if (query.type !== 'PressNotices') return base
    return {
      ...base,
      next_cursor: query.cursor ? null : 'next',
      press_notices: query.cursor
        ? [notice, { ...notice, id: 'old', sequence: 1 }]
        : [notice],
    }
  }
  const disabled = await readMailbox(read)
  expect(disabled.pressNotices).toEqual([])
  expect(reads.some((q) => q.type === 'PressNotices')).toBe(false)
  const inbox = await readMailbox(read, true, true)
  expect(inbox.pressNotices?.map((n) => n.id)).toEqual(['new', 'old'])
  expect(reads.filter((q) => q.type === 'PressNotices')).toEqual([
    {
      type: 'PressNotices',
      cursor: null,
      limit: 50,
      archived: true,
      unread_only: false,
    },
    {
      type: 'PressNotices',
      cursor: 'next',
      limit: 50,
      archived: true,
      unread_only: false,
    },
  ])
})

it('moves each delivered letter between folders and reconciles only its own read receipt', () => {
  const notice = {
    id: 'first',
    type: 'Clipping' as const,
    sequence: 1,
    created_at: 1,
    read: false,
    edition: 'e',
    clipping: 'c',
    headline: 'In print',
  }
  const inbox = {
    ...mailbox,
    pressNotices: [notice, { ...notice, id: 'second' }],
  }
  const empty = { conversations: [], circulars: [] }
  const after = updateMailboxFolders(
    { mailbox: inbox, archivedMailbox: empty },
    { type: 'HidePressNotice', notice: 'first' },
  )
  expect(after.mailbox?.pressNotices?.map((n) => n.id)).toEqual(['second'])
  expect(after.archivedMailbox?.pressNotices).toEqual([notice])
  const opened = updateMailboxFolders(after, {
    type: 'ReadPressNotice',
    notice: 'first',
  })
  const restored = updateMailboxFolders(opened, {
    type: 'RestorePressNotice',
    notice: 'first',
  })
  expect(restored.archivedMailbox?.pressNotices).toEqual([])
  expect(restored.mailbox?.pressNotices?.map((n) => [n.id, n.read])).toEqual([
    ['second', false],
    ['first', true],
  ])
})
