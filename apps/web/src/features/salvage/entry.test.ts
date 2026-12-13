import { expect, it } from 'vitest'
import { missionEntry } from './entry'

const closed = { salvage: false, open: false, loading: false, failure: null }
const virtual = { galaxy: 1, system: 101 }

it('does not redirect an unresolved or temporarily unavailable observation', () => {
  expect(missionEntry({ ...closed, loading: true }, virtual, 100).mode).toBe(
    'checking',
  )
  expect(
    missionEntry(
      {
        ...closed,
        failure: { scope: 'u', operation: 'status', report: 'unavailable' },
      },
      virtual,
      100,
    ).mode,
  ).toBe('retry')
})
it('preserves the browsed system before and after an installation disappears', () => {
  const map = { galaxy: 1, system: 19 }
  expect(missionEntry(closed, map, 100)).toEqual({
    mode: 'map',
    returnMap: map,
  })
  expect(
    missionEntry({ ...closed, open: true, salvage: true }, map, 100),
  ).toEqual({ mode: 'log', returnMap: map })
})
it('only drops an unavailable virtual system', () => {
  expect(missionEntry(closed, virtual, 100).returnMap).toEqual({})
  expect(
    missionEntry({ ...closed, open: true }, virtual, 100).returnMap,
  ).toEqual(virtual)
  expect(missionEntry(closed, virtual, 500).returnMap).toEqual(virtual)
})
