import { it, expect } from 'vitest'
import {
  cargoProgress,
  stationLog,
  guardHours,
  shift,
  forecast,
  cargoEffect,
  yardPlan,
  type Yard,
} from './model'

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

it('reserves the dock once and awards the next full bank only after covering the hull', () => {
  const bill = { metal: 100, crystal: 100, deuterium: 100 }
  const y = {
    bill,
    installed: { metal: 100, crystal: 96, deuterium: 100 },
    dock: { crystal: 3 },
    ark: {
      bill,
      capacity: { metal: 100, crystal: 120, deuterium: 120 },
      odds: { shield_cost: 5, fuel_cost: 5, step: 2.5 },
    },
  } as Yard
  expect(yardPlan(y)).toMatchObject({
    lit: false,
    hull: { crystal: 1 },
    extra: { crystal: 20, deuterium: 20 },
  })
  expect(cargoEffect(y, { crystal: 5 })).toEqual({ completes: true, bonus: 0 })
  expect(cargoEffect(y, { crystal: 6, deuterium: 10 })).toEqual({
    completes: true,
    bonus: 7.5,
  })
  expect(yardPlan({ ...y, installed: { crystal: 102 } })).toMatchObject({
    lit: true,
    cabins: 10,
  })
})

it('prepares enough time on Hold to stay past the shift, including an exact boundary', () => {
  const next_shift = Date.UTC(2026, 11, 18, 18)
  expect(
    guardHours({ next_shift, observed_at: Date.UTC(2026, 11, 18, 14) } as Yard),
  ).toBe(8)
  expect(
    guardHours({
      next_shift,
      observed_at: Date.UTC(2026, 11, 18, 16, 10),
    } as Yard),
  ).toBe(2)
})

it('separates installed hull from exposed cargo and excludes optional banks', () => {
  const y = {
    bill: { metal: 100, crystal: 100, deuterium: 100 },
    installed: { metal: 10, crystal: 110 },
    dock: { metal: 20, deuterium: 105 },
  } as Yard
  expect(cargoProgress(y)).toEqual([
    { resource: 'metal', goal: 100, installed: 10, waiting: 20, needed: 70 },
    { resource: 'crystal', goal: 100, installed: 100, waiting: 0, needed: 0 },
    { resource: 'deuterium', goal: 100, installed: 0, waiting: 100, needed: 0 },
  ])
})
it('places personal flights and deliveries alongside station events by actual time', () => {
  const yard = {
    watch: [{ at: 1, report: null, role: 'keel.launch.hold' }],
    history: [{ at: 3, report: 'private' }],
    shifts: [{ at: 4 }],
    ark: { events: [{ at: 2, kind: 'bell' }] },
  } as Yard
  expect(stationLog(yard).map((e) => e.type)).toEqual([
    'shift',
    'load',
    'event',
    'flight',
  ])
})
