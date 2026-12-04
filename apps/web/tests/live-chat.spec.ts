import { unexpectedFixtureApi } from './fixtures/api-diagnostics'
import { test, expect } from './fixtures/test'
import {
  binding,
  body,
  fixtureApiPath,
  id,
  installGameFixture,
  matchesFixtureContext,
} from './fixtures/game'
import { withFixtureResponse } from './fixtures/responses'
import type { components } from '../src/contracts'

type S = components['schemas']
const peer = id(623)
const global: S['ChatRoom'] = { type: 'Global' }
const dm: S['ChatRoom'] = { type: 'Direct', player: peer }
const message: S['ChatMessage'] = {
  id: id(624),
  sequence: '1',
  sender: peer,
  sender_name: 'Mira',
  body: 'Any recyclers nearby?',
  sent_at: 1793120000000,
}
const title =
  'a player opens a sender dossier in Global and sends a private reply without leaving the shipyard'
test.use({ hasTouch: true, viewport: { width: 390, height: 844 } })
test(title, async ({ page }) => {
  await installGameFixture(page, {
    protocol: 4,
    extraCapabilities: ['LiveChat'],
  })
  const queryPath = fixtureApiPath(page, 'chat/query'),
    commandPath = fixtureApiPath(page, 'chat/commands')
  const replies: S['ChatMessage'][] = []
  await page.route(
    (url) => url.pathname === queryPath,
    (route) => {
      if (route.request().method() !== 'POST')
        return unexpectedFixtureApi(route)
      const { context, query } = route
        .request()
        .postDataJSON() as S['ChatQueryRequest']
      expect(matchesFixtureContext(context)).toBe(true)
      if (query.type !== 'History' && query.type !== 'Rooms')
        return unexpectedFixtureApi(route)
      const room = query.type === 'History' ? query.room : global
      expect(room).toEqual(room.type === 'Direct' ? dm : global)
      const isDirect = room.type === 'Direct'
      const rooms: S['ChatRoomSummary'][] = [
        {
          room: global,
          label: 'Global',
          latest: message,
          read_through: '1',
          unread: 0,
        },
      ]
      if (replies.length || isDirect)
        rooms.push({
          room: dm,
          label: 'Mira',
          latest: replies.at(-1) ?? null,
          unread: 0,
          read_through: '0',
        })
      return route.fulfill({
        json: {
          ...context,
          rooms:
            query.type === 'History'
              ? rooms.filter((r) => r.room.type === room.type)
              : rooms,
          messages:
            query.type === 'History' ? (isDirect ? replies : [message]) : [],
        },
      })
    },
  )
  await page.route(
    (url) => url.pathname === commandPath,
    (route) => {
      if (route.request().method() !== 'POST')
        return unexpectedFixtureApi(route)
      const { context, command_id, action } = route
        .request()
        .postDataJSON() as S['ChatCommandRequest']
      expect(matchesFixtureContext(context)).toBe(true)
      expect(action).toEqual({ type: 'Send', room: dm, body: 'Sending two.' })
      replies.push({
        ...message,
        id: id(625),
        sequence: '2',
        sender: binding.player,
        sender_name: 'Commander',
        body: 'Sending two.',
      })
      return route.fulfill({ json: { command_id } })
    },
  )
  const path = '/u/andromeda/b/' + body.id + '/shipyard'
  const delivered =
    (type: string) => (r: import('@playwright/test').Response) =>
      new URL(r.url()).pathname === queryPath &&
      r.request().postDataJSON().query.type === type
  await withFixtureResponse(page, delivered('Rooms'), () => page.goto(path))
  await page.getByTestId('command-orb').tap()
  await withFixtureResponse(page, delivered('History'), () =>
    page.getByRole('button', { name: 'Chat', exact: true }).tap(),
  )
  const chat = page.getByRole('dialog', { name: 'Chat', exact: true })
  await chat.getByRole('button', { name: 'Mira profile details' }).tap()
  await page.getByRole('button', { name: 'Chat with Mira' }).tap()
  const box = chat.getByRole('textbox', { name: 'Message Mira' })
  await box.fill('Sending two.')
  await withFixtureResponse(
    page,
    (r) =>
      r.request().method() === 'POST' &&
      new URL(r.url()).pathname === commandPath &&
      r.request().postDataJSON().action?.room?.player === peer &&
      r.request().postDataJSON().action.type === 'Send',
    () => chat.getByRole('button', { name: 'Send chat message' }).tap(),
  )
  await expect(
    chat
      .getByRole('log', { name: 'Mira chat history' })
      .getByText('Sending two.', { exact: true }),
  ).toBeVisible()
  await expect(page).toHaveURL(new RegExp(path + '$'))
})
