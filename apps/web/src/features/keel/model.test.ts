import { it, expect } from 'vitest'
import { shift, forecast, type Yard } from './model'

it('gives the full three hours on the dock and includes the last qualifying millisecond', () => {
  expect(shift(Date.UTC(2026, 11, 18, 14, 10))).toBe(Date.UTC(2026, 11, 18, 18))
  expect(shift(Date.UTC(2026, 11, 18, 15, 1))).toBe(Date.UTC(2026, 11, 19))
  expect(shift(Date.UTC(2027, 0, 3, 15))).toBe(Date.UTC(2027, 0, 3, 18))
  expect(shift(Date.UTC(2027, 0, 3, 15, 0, 0, 1))).toBeNull()
})
it('uses the quoted load against unreserved needs for the chosen order alone', () => {
  const y = {
    bill: { metal: 100 },
    dock: { metal: 30 },
    installed: { metal: 60 },
    battery: { metal: 20 },
    sponsored: { metal: 2 },
  } as Yard
  const intent = {
    origin: 'home',
    mission: 'Transport' as const,
    speed_percent: 100 as const,
    ships: [],
    destination: {
      type: 'Body' as const,
      expected_kind: 'Planet' as const,
      id: 'yard',
      expected_owner: 'crew',
    },
    cargo: { metal: '15000000', crystal: '2000000', deuterium: '0' },
  }
  expect(forecast(y, intent, 0)).toMatchObject({
    accepted: { metal: 10 },
    returned: { metal: 5, crystal: 2 },
  })
  expect(forecast(y, { ...intent, keel_defenses: true }, 0)).toMatchObject({
    accepted: { metal: 15 },
    remaining: { metal: 3 },
  })
  expect(forecast(y, intent, Date.UTC(2027, 0, 3, 16))).toMatchObject({
    accepted: { metal: 0 },
    returned: { metal: 15 },
  })
})
