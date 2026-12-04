import { expect, it } from 'vitest'
import {
  chatAudienceOptions,
  chatDestination,
  type ChatDestination,
} from './chat-navigation'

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

it('keeps Global first when Alliance is added and groups private unread counts under Direct Messages', () => {
  const open = { room: global.room, unread: 0 }
  const mine = { room: alliance.room, unread: 0 }
  const directs = ['Mira', 'Vega'].map((player) => ({
    room: { type: 'Direct' as const, player },
    unread: 2,
  }))
  expect(chatAudienceOptions([open])).toEqual([
    { value: 'Global', label: 'Global' },
    { value: 'Direct', label: 'Direct\u00a0Messages' },
  ])
  expect(chatAudienceOptions([mine, ...directs, open])).toEqual([
    { value: 'Global', label: 'Global' },
    { value: 'Alliance', label: 'Alliance' },
    { value: 'Direct', label: 'Direct\u00a0Messages ·\u00a04' },
  ])
})
