import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import {
  SocialController,
  emptySocialView,
  type SocialView,
} from '../../client-model/social'
import { MessagesView } from './messages-view'
const history: SocialView = {
  binding: { universe: 'u', epoch: 'e', account: 'a', player: 'self' },
  request_id: 'r',
  ...emptySocialView(),
  contact: {
    player: 'peer',
    username: 'Nova',
    blocked: false,
    request: null,
    requested_by: null,
    accepted: false,
  },
}
function render(
  patch: Partial<ReturnType<SocialController['store']['getState']>>,
  circular?: string,
) {
  const controller = new SocialController({
    newId: () => 'id',
    command: async () => null,
    read: async () => null,
  })
  return renderToStaticMarkup(
    createElement(MessagesView, {
      drafts: { get: () => '', set: () => {} },
      controller,
      state: { ...controller.store.getState(), ...patch },
      self: 'self',
      player: circular ? undefined : 'peer',
      circular,
      tab: circular ? 'Circulars' : 'Conversations',
      select: () => {},
    }),
  )
}
it('initial history loading has a status while a pending refresh retains the empty conversation and composer', () => {
  expect(render({ historyRequest: 'latest' })).toContain('Loading messages…')
  const html = render({ history, historyRequest: 'newer' })
  expect(html).toContain('Start your conversation.')
  expect(html).toContain('Send message')
  expect(html).not.toContain('Loading messages…')
})
it('a background error keeps delivered history and offers an explicit retry', () => {
  const html = render({ history, error: 'History unavailable' })
  expect(html).toContain('role="alert"')
  expect(html).toContain('History unavailable')
  expect(html).toContain('Retry messages')
  expect(html).toContain('Send message')
})
it('blocked history replaces the composer with an explanation', () => {
  const html = render({
    history: { ...history, contact: { ...history.contact!, blocked: true } },
  })
  expect(html).toContain(
    'This player is blocked. Unblock them to send messages.',
  )
  expect(html).not.toContain('aria-label="Send message"')
})

it('opening the second circular by ID shows only that dispatch', () => {
  const first = {
    id: 'first',
    alliance: 'a',
    alliance_name: 'Meridian',
    alliance_tag: 'MP',
    sender: 'self',
    sender_name: 'Atlas',
    sent_at: 123,
    read: true,
    body: 'Meet the freighter.',
  }
  const second = { ...first, id: 'second', body: 'Escort returns tomorrow.' }
  const html = render(
    { list: { ...history, circulars: [first, second] } },
    'second',
  )
  expect(html).toContain('Escort returns tomorrow.')
  expect(html).not.toContain('Meet the freighter.')
  expect(html).toContain('Back to inbox')
})

it('a war circular identifies the office without exposing an officer profile or a private reply', () => {
  const item = {
    id: 'war',
    alliance: 'a',
    alliance_name: 'Meridian',
    alliance_tag: 'MP',
    sender_name: 'Alliance war office',
    sent_at: 123,
    read: true,
    body: 'War begins tomorrow.',
  }
  const read = (circular: SocialView['circulars'][number]) =>
    render({ list: { ...history, circulars: [circular] } }, item.id)
  const automated = read({ ...item, automated: true })
  expect(automated).toContain('Alliance war office')
  expect(automated).not.toContain('Reply privately')
  expect(automated).not.toContain('profile details')
  expect(read({ ...item, sender: 'peer', sender_name: 'Nova' })).toContain(
    'Reply privately',
  )
})
