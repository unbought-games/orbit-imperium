import { expect, it } from 'vitest'
import type { components } from '../../contracts'
import type { Briefing } from '../salvage/actions'
import {
  invitationLabel,
  fieldAmounts,
  matchHull,
  recoveryQuote,
} from './salvage'
type S = components['schemas']
it('caps each potential contribution at the remaining hull after exposed cargo and installed stock', () => {
  const data = {
    keel: {
      bill: { metal: 100, crystal: 100, deuterium: 100 },
      installed: { metal: 40, crystal: 100 },
      dock: { metal: 50 },
    },
  } as Briefing
  expect(matchHull(data, { metal: 600, crystal: 50, deuterium: 60 })).toEqual({
    metal: 10,
    crystal: 0,
    deuterium: 60,
  })
  expect(matchHull({} as Briefing, { metal: 600 })).toBeUndefined()
})
it('uses the lower of quoted free cargo and harvester lift, including the legacy profile', () => {
  const q = {
    intent: { ships: [{ ship_type: 'Recycler', count: '3' }] },
    maximum_payload: '59700000000',
    duration_ms: 8000,
    fuel: '300000000',
  } as S['FleetTerms4']
  expect(recoveryQuote(q)).toEqual({
    duration: 8000,
    fuel: 300n,
    capacity: 59700n,
  })
  expect(
    recoveryQuote({
      ...q,
      maximum_payload: '81000000000',
      cargo_profile: { per_ship: {}, harvest_per_recycler: 25000 },
    }).capacity,
  ).toBe(75000n)
  expect(
    fieldAmounts({ field_identity: 'a', metal: '500', crystal: '80' }),
  ).toEqual({ metal: 500, crystal: 80, deuterium: 0 })
})
it('explains a closed invitation separately from the five-captain and sixteen-fleet limits', () => {
  const group: S['AttackGroup4'] = {
    id: 'group',
    initiator: '0',
    revision: 1,
    coordinates: { galaxy: 1, system: 1, position: 1 },
    target: {
      type: 'Body',
      id: 'target',
      expected_owner: 'defender',
      expected_kind: 'Planet',
    },
    can_join: false,
    arrival_at: 1000,
    joining_open: true,
    members: Array.from({ length: 5 }, (_, i) => ({
      owner: String(i),
      own_fleet: null,
      ships: [],
    })),
  }
  expect(invitationLabel(group, 100, '6')).toBe('Captain limit reached')
  expect(invitationLabel(group, 1000, '6')).toBe('Joining closed')
  expect(
    invitationLabel(
      { ...group, members: Array(16).fill(group.members[0]) },
      100,
      '0',
    ),
  ).toBe('Fleet limit reached')
})
