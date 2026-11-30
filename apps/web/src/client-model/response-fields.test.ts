import { expect, it } from 'vitest'
import { bootstrapFixture, id } from '../test-support/bootstrap'
import { decodeResponse, validate } from './schema'

it('ignores additive bootstrap fields in objects and arrays while preserving checked game facts', () => {
  const expected = bootstrapFixture(4)
  const raw = structuredClone(expected)
  if (
    raw.result.status !== 'authenticated' ||
    raw.result.game.status !== 'ready'
  )
    throw Error('fixture')
  Object.assign(raw, { future: 'new' })
  Object.assign(raw.result.session.memberships[0], { population: '5' })
  Object.assign(raw.result.game.snapshot.candidate.binding, { shard: 9 })
  expect(decodeResponse('Bootstrap', raw)).toEqual(expected)
  Object.assign(raw.result.session.memberships[0], { universe_name: 5 })
  expect(() => decodeResponse('Bootstrap', raw)).toThrow()
})

it('keeps a bound order receipt and a stream event usable across additive changes', () => {
  const binding = {
    account: id(1),
    player: id(2),
    universe: id(3),
    epoch: id(4),
  }
  const receipt = {
    protocol: 4,
    binding,
    command_id: id(5),
    admitted_at: 1000,
    executed_at: null,
    status: 'Pending',
  }
  const update = { binding, cursor: null, event: { type: 'Reset' } }
  expect(
    decodeResponse('GameReceipt', {
      ...receipt,
      binding: { ...binding, shard: 1 },
      extra: [],
    }),
  ).toEqual(receipt)
  expect(
    decodeResponse('GameUpdate', {
      ...update,
      event: { ...update.event, extra: true },
    }),
  ).toEqual(update)
  expect(() =>
    validate('QueryContext', {
      binding: { ...binding, shard: 1 },
      request_id: id(6),
    }),
  ).toThrow()
})

it('preserves the wire distinction between a dictionary and an array', () => {
  expect(() => decodeResponse('PublicPlayerNames4', ['wrong'])).toThrow()
  expect(() => decodeResponse('BodyAppearances', [])).toThrow()
})

it('ignores a new field on a tagged value and refuses conflicting known tags', () => {
  const player = { Player: id(7) }
  expect(decodeResponse('CombatIdentity4', { ...player, extra: true })).toEqual(
    player,
  )
  for (const Npc of [id(8), 'invalid'])
    expect(() =>
      decodeResponse('CombatIdentity4', { ...player, Npc }),
    ).toThrow()
})
