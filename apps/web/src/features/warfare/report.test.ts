import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { it, expect } from 'vitest'
import { CombatReport } from '../combat-report'
const render = (shared: boolean, homecoming: number | null) =>
  renderToStaticMarkup(
    createElement(CombatReport, {
      shared,
      payload: {
        kind: 'Combat',
        at: homecoming && homecoming + 2000,
        warfare: {
          origin: { galaxy: 1, system: 48, position: 7 },
          homecoming,
          ships: 4,
          ship: 'Large Cargo',
        },
      },
    }),
  )
it('keeps the homecoming in the private report, even if a shared payload carries the annotation', () => {
  const time = Date.parse('2026-12-15T19:01:53Z')
  expect(render(false, time)).toContain('4 Large Cargos due home')
  expect(render(false, time)).toContain('2026-12-15T19:01:53.000Z')
  expect(render(false, time)).toContain('struck 2 seconds later')
  expect(render(true, time)).not.toContain('19:01:53')
  expect(render(true, time)).not.toContain('1:48:7')
  expect(render(false, null)).toContain('A probe led the Sons')
  expect(render(false, null)).not.toContain('The Bell saw')
})
