import { expect, it } from 'vitest'
import { coverage } from './timing'
it('requires arrival before impact and a paid stay past impact', () => {
  const impact = Date.UTC(2026, 11, 20, 21, 40)
  const travel = 75 * 60000
  const cutoff = Date.UTC(2026, 11, 20, 20, 25)
  expect(coverage(cutoff - 1, travel, 1, impact)).toMatchObject({
    deadline: cutoff,
    covers: true,
  })
  expect(coverage(cutoff, travel, 2, impact).late).toBe(true)
  expect(coverage(cutoff - 3600000, travel, 1, impact).covers).toBe(false)
  expect(coverage(cutoff - 3600000, travel, 2, impact).covers).toBe(true)
})
