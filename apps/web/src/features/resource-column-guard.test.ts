import { afterEach, expect, it, vi } from 'vitest'
import { resourceColumnGuard } from './resource-column-guard'

afterEach(() => vi.useRealTimers())

it('collapses immediately but waits for a burst to settle before restoring columns again', () => {
  vi.useFakeTimers()
  let rows = false
  let overflow = false
  const guard = resourceColumnGuard(
    () => rows,
    () => {
      rows = overflow
    },
  )
  function update(tooWide: boolean) {
    overflow = tooWide
    guard.update()
    return rows
  }

  expect(update(true)).toBe(true)
  expect(update(false)).toBe(false)
  expect(update(true)).toBe(true)
  for (let i = 0; i < 6; i++) {
    expect(update(false)).toBe(true)
    vi.advanceTimersByTime(200)
    expect(update(true)).toBe(true)
  }
  vi.advanceTimersByTime(500)
  expect(rows).toBe(true)
  expect(update(false)).toBe(false)
  expect(update(true)).toBe(true)
  expect(update(false)).toBe(true)
  vi.advanceTimersByTime(500)
  expect(rows).toBe(false)

  expect(update(true)).toBe(true)
  expect(update(false)).toBe(true)
  guard.dispose()
  vi.advanceTimersByTime(500)
  expect(rows).toBe(true)
})
