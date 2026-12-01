import type { Page } from '@playwright/test'
import type { components } from '../../src/contracts'
import { binding, id, matchesFixtureContext } from './game'
import { pressStory, pressEdition } from './newspaper'
type S = components['schemas']
export const interviewId = id(920)
export const noticeId = id(921)
export const interviewQuestion =
  'What did the crews see when the field cleared?'
export const pressReply = 'The second transmission was a relay.'
export async function installPressNotices(page: Page) {
  const question: Extract<S['PressNotice'], { type: 'Interview' }> = {
    type: 'Interview',
    id: noticeId,
    interview: interviewId,
    byline: 'Vera Wake',
    sequence: 2,
    created_at: pressEdition.published_at + 60000,
    deadline: pressEdition.published_at + 86400000,
    question: interviewQuestion,
    replies: [],
    read: false,
  }
  const clipping: S['PressNotice'] = {
    type: 'Clipping',
    id: id(922),
    sequence: 1,
    created_at: pressEdition.published_at,
    edition: pressEdition.id,
    clipping: pressStory.id,
    headline: pressStory.headline,
    read: true,
  }
  const notices = [question, clipping]
  const archived = new Set<string>()
  const peer = id(930)
  const message: S['SocialConversation'] = {
    contact: {
      player: peer,
      username: 'Nova',
      blocked: false,
      request: null,
      requested_by: null,
      accepted: false,
    },
    latest: {
      id: id(931),
      sender: peer,
      sequence: '1',
      sent_at: pressEdition.published_at + 30000,
      body: 'The cargo transfer is complete.',
    },
    unread: false,
  }
  const social = '/v1/universes/' + binding.universe + '/social/'
  await page.route(
    (url) => url.pathname === social + 'query',
    (r) => {
      if (r.request().method() !== 'POST') return r.fallback()
      const { context, query } = r.request().postDataJSON()
      if (!matchesFixtureContext(context) || query.cursor) return r.fallback()
      const base: S['SocialView'] = {
        ...context,
        conversations: [],
        messages: [],
        circulars: [],
        contacts: [],
        contact: null,
        next_cursor: null,
      }
      if (query.type === 'PressNotices')
        return r.fulfill({
          json: {
            ...base,
            press_notices: notices.filter(
              (n) =>
                !!query.archived === archived.has(n.id) &&
                (!query.unread_only || !n.read),
            ),
          },
        })
      if (query.type === 'Conversations')
        return r.fulfill({ json: { ...base, conversations: [message] } })
      return r.fallback()
    },
  )
  await page.route(
    (url) => url.pathname === social + 'commands',
    (r) => {
      if (r.request().method() !== 'POST') return r.fallback()
      const { context, action, command_id } = r.request().postDataJSON()
      const target = notices.find((n) => n.id === action.notice)
      if (!matchesFixtureContext(context) || !target) return r.fallback()
      if (action.type === 'ReadPressNotice') target.read = true
      else if (action.type === 'HidePressNotice') archived.add(target.id)
      else if (action.type === 'RestorePressNotice') archived.delete(target.id)
      else return r.fallback()
      return r.fulfill({ json: { command_id, message: null } })
    },
  )
  await page.route(
    (url) =>
      url.pathname ===
      '/v1/universes/' + binding.universe + '/newspaper/commands',
    (r) => {
      if (
        r.request().method() !== 'POST' ||
        r.request().headers()['x-csrf-token'] !== 'fixture'
      )
        return r.fallback()
      const { context, action, command_id } = r.request().postDataJSON()
      if (
        !matchesFixtureContext(context) ||
        action.type !== 'Reply' ||
        action.interview !== interviewId
      )
        return r.fallback()
      question.replies.push({
        id: id(932),
        sent_at: pressEdition.published_at + 120000,
        body: action.body,
      })
      question.read = true
      return r.fulfill({ json: { id: id(932), command_id } })
    },
  )
}
