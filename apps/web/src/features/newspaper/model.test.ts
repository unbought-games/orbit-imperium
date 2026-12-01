import { expect, it } from 'vitest'
import {
  printedCaption,
  authorCursor,
  isRehearsalEdition,
  paperName,
  pressDate,
} from './model'
it('labels only an issue beyond the serving date in UTC as time-advanced', () => {
  const evening = Date.parse('2026-11-30T23:59:59Z')
  expect(pressDate(evening)).toBe('Monday, November 30, 2026')
  expect(
    isRehearsalEdition({
      published_at: Date.parse('2026-12-02T12:00:00Z'),
      servedAt: evening,
    }),
  ).toBe(true)
  expect(
    isRehearsalEdition({
      published_at: Date.parse('2026-11-30T12:00:00Z'),
      servedAt: evening,
    }),
  ).toBe(false)
  expect(
    isRehearsalEdition({
      published_at: Date.parse('2026-11-29T12:00:00Z'),
      servedAt: evening,
    }),
  ).toBe(false)
  expect(isRehearsalEdition({ published_at: evening, servedAt: NaN })).toBe(
    false,
  )
})
it('keeps a rehearsal labelled after its date and honors an explicit ordinary publication', () => {
  const published_at = Date.parse('2026-11-30T12:00:00Z')
  expect(
    isRehearsalEdition({
      published_at,
      rehearsal: true,
      servedAt: published_at + 86400000,
    }),
  ).toBe(true)
  expect(
    isRehearsalEdition({
      published_at,
      rehearsal: false,
      servedAt: published_at - 86400000,
    }),
  ).toBe(false)
})
it('uses the printed masthead with a named fallback before publication', () => {
  expect(paperName('The Pioneer Record', 'Andromeda')).toBe(
    'The Pioneer Record',
  )
  expect(paperName(' ', 'Andromeda')).toBe('The Andromeda Record')
})
it('reads a public archive cursor as an immutable identifier', () => {
  expect(authorCursor('Vera Wake')).toBeUndefined()
  expect(authorCursor('00000000-0000-4000-8000-000000000001')).toBe(
    '00000000-0000-4000-8000-000000000001',
  )
})

it('prints the author’s caption and omits a legacy image-production credit', () => {
  expect(printedCaption('  The crews left before the photographer.  ')).toBe(
    'The crews left before the photographer.',
  )
  expect(
    printedCaption(
      'AI-generated editorial illustration based on the published account.',
    ),
  ).toBe('')
  expect(
    printedCaption(
      'AI-generated editorial illustration using game reference artwork for Meridian.',
    ),
  ).toBe('')
})
