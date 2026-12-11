import { expect, it } from 'vitest'
import { orbHints, orbHintWindow } from './orb-hints'

it.each([0, 1, 2, 3, 0xffffffff])(
  'keeps all ten fragments distinct and at least five minutes apart for seed %s',
  (seed) => {
    const player =
      '00000000-0000-4000-8000-' + seed.toString(16).padStart(12, '0')
    const phase = seed % 360_000
    const lines = new Set<string>()
    for (let slot = 1; slot <= 10; slot++) {
      const start = phase + slot * 360_000
      const clue = orbHintWindow(start, player)
      expect(clue).not.toBeNull()
      lines.add(clue!.text)
      expect(orbHintWindow(start + 14_999, player)).toEqual(clue)
      for (const t of [
        start - 1,
        start + 15_000,
        start + 15_000 + 300_000,
        start + 359_999,
      ])
        expect(orbHintWindow(t, player)).toBeNull()
    }
    expect(lines.size).toBe(10)
    expect(lines).toEqual(new Set(orbHints))
  },
)
