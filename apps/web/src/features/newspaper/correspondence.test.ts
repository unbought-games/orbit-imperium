import { expect, it } from 'vitest'
import {
  conversationSummary,
  conversationTitle,
  responseAction,
  type Correspondence,
} from './correspondence'

const thread: Correspondence = {
  type: 'Interview',
  id: 'notice',
  interview: 'thread',
  byline: 'Ada Keen',
  sequence: 1,
  created_at: 100,
  read: false,
  question: 'Did the courier arrive?',
  deadline: 500,
  replies: [],
}

it('keeps legacy replies on record and requires specific consent for a modern quote', () => {
  expect(responseAction(thread, 'Yes', true)).toEqual({
    type: 'Reply',
    interview: 'thread',
    body: 'Yes',
  })
  const current = { ...thread, muted: false }
  expect(responseAction(current, 'Maybe', false)).toEqual({
    type: 'Respond',
    interview: 'thread',
    body: 'Maybe',
    on_record: false,
  })
  expect(responseAction(current, 'Yes', true)).toEqual({
    type: 'Respond',
    interview: 'thread',
    body: 'Yes',
    on_record: true,
  })
  expect(responseAction(thread, 'Private', false).type).toBe('Respond')
})

it('shows the most recent speaker and time on one byline even when the topic began with a player note', () => {
  const opening = { ...thread, personal: true, muted: true, from_player: true }
  expect(conversationSummary(opening)).toMatchObject({
    title: 'Ada Keen',
    preview: 'You · Did the courier arrive?',
    at: 100,
  })
  const reply = {
    id: 'r',
    body: 'Thank you!',
    sent_at: 200,
    personal: true,
    from_writer: true,
  }
  expect(conversationSummary({ ...opening, replies: [reply] })).toMatchObject({
    preview: 'Personal note · Thank you!',
    at: 200,
  })
  expect(
    conversationSummary({
      ...opening,
      replies: [
        reply,
        {
          ...reply,
          id: 'r2',
          body: 'Any comment?',
          sent_at: 300,
          personal: false,
        },
      ],
    }),
  ).toMatchObject({ preview: 'Request for comment · Any comment?', at: 300 })
})

it('keeps the latest request visible after a personal answer in the same thread', () => {
  const question = {
    id: 'r1',
    body: 'Who flew?',
    sent_at: 200,
    personal: false,
    from_writer: true,
  }
  const answer = {
    id: 'r2',
    body: 'No comment',
    sent_at: 300,
    personal: true,
    from_writer: false,
  }
  expect(
    conversationTitle({
      ...thread,
      personal: true,
      muted: false,
      replies: [question, answer],
    }),
  ).toBe('Request for comment')
})
