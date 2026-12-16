import { it, expect } from 'vitest'
import { enlistment } from './recruitment-model'

it('keeps the public account available without inventing a personal invitation', () => {
  expect(enlistment({ membership: 'none', invitation: null })).toMatchObject({
    invited: false,
    member: false,
    title: 'A human claim',
  })
  expect(
    enlistment({ membership: 'other', invitation: 'battle' }),
  ).toMatchObject({ invited: true, member: false })
})
it('gives a captain who declined a new direction and still lets them enlist later', () => {
  expect(
    enlistment({ membership: 'other', invitation: 'declined' }),
  ).toMatchObject({ invited: false, title: 'Chart the crossing' })
  expect(enlistment({ membership: 'sons', invitation: 'declined' })).toEqual({
    member: true,
    invited: false,
    declined: false,
    title: 'Orders from Vigil',
  })
})
