import { expect, it } from 'vitest'
import { inboxTimestamp, sameMessageDay } from './presentation'
it('separates local calendar days, including year changes', () => {
  expect(
    sameMessageDay(
      new Date(2026, 9, 30, 10).getTime(),
      new Date(2026, 9, 30, 23).getTime(),
    ),
  ).toBe(true)
  expect(
    sameMessageDay(
      new Date(2026, 9, 30, 23).getTime(),
      new Date(2026, 9, 31, 0).getTime(),
    ),
  ).toBe(false)
  expect(
    sameMessageDay(
      new Date(2025, 9, 30).getTime(),
      new Date(2026, 9, 30).getTime(),
    ),
  ).toBe(false)
})

it('shows the local time today, the month and day on earlier dates, and the year across years', () => {
  const now = new Date(2026, 0, 3, 9).getTime()
  const today = new Date(2026, 0, 3, 0, 4)
  const yesterday = new Date(2026, 0, 2, 23, 57)
  const lastYear = new Date(2025, 11, 31, 12, 0)
  expect(inboxTimestamp(+today, now)).toBe(
    today.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' }),
  )
  expect(inboxTimestamp(+yesterday, now)).toBe(
    yesterday.toLocaleDateString(undefined, { month: 'short', day: 'numeric' }),
  )
  expect(inboxTimestamp(+lastYear, now)).toBe(
    lastYear.toLocaleDateString(undefined, {
      month: 'short',
      day: 'numeric',
      year: 'numeric',
    }),
  )
})
