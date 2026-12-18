import { expect, it } from 'vitest'
import {
  clock,
  duration,
  orderPage,
  restriction,
  type MobilizationData,
  type Yard,
} from './orders'

const empty = { metal: 0, crystal: 0, deuterium: 0 }
const yard: Yard = {
  planet: 'home',
  name: 'Home',
  coordinates: '1:2:3',
  level: 0,
  fields: 1,
  until: null,
  ready: true,
  quote: 'first',
  jobs: [],
  freight: 0,
  aid: empty,
  value: empty,
}
const m: MobilizationData = {
  closed: false,
  stopped: false,
  restricted: false,
  receipt: null,
  supplies: [],
  end: 1799006400000,
  yards: [yard],
}

it('offers the last free field and distinguishes paid work from an unavailable or closed yard', () => {
  expect(restriction(m, yard)).toBeUndefined()
  const busy = {
    ...yard,
    ready: false,
    fields: 0,
    until: Date.UTC(2026, 11, 19, 20, 2, 1),
  }
  expect(restriction(m, busy)).toContain('Dec 19, 20:02:01 UTC')
  expect(restriction(m, { ...busy, until: null })).toContain('No free field')
  expect(restriction({ ...m, closed: true }, busy)).toContain('closed')
  expect(restriction({ ...m, stopped: true }, yard)).toContain('standing by')
  expect(restriction({ ...m, restricted: true }, yard)).toContain(
    'Resume gameplay',
  )
  expect(clock(m.end)).toBe('Jan 3, 20:00:00 UTC')
})
it('keeps the seconds on long orders and routes starter work to the appropriate catalog', () => {
  expect(duration(196273000)).toBe('54h 31m 13s')
  expect(duration(1000)).toBe('1s')
  expect(orderPage('RoboticsFactory')).toBe('facilities')
  expect(orderPage('Shipyard')).toBe('facilities')
  expect(orderPage('SmallCargo')).toBe('shipyard')
})
