import { expect, it } from 'vitest'
import { chatDestination, type ChatDestination } from './chat-navigation'

const global: ChatDestination = { room: { type: 'Global' }, label: 'Global' }
const alliance: ChatDestination = {
  room: { type: 'Alliance', alliance: 'alliance-1' },
  label: 'Nightwatch',
}

it('opens Alliance first and preserves an explicitly chosen Global audience when Alliance becomes available', () => {
  expect(chatDestination([global, alliance], null)).toEqual(alliance)
  expect(chatDestination([global, alliance], global)).toEqual(global)
})

it('leaves the composer when the selected alliance disappears, without exposing an alliance draft to Global', () => {
  expect(chatDestination([global], alliance)).toBe('direct')
})

it('opens an unsolicited direct conversation before it exists in the recipient list', () => {
  const peer: ChatDestination = {
    room: { type: 'Direct', player: 'mira' },
    label: 'Mira',
  }
  expect(chatDestination([global], peer)).toEqual(peer)
})
