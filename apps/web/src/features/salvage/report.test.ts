import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { ReportObservation } from '../report-observation'

function report(fixes: number[], completed = true, tile: string | null = null) {
  return renderToStaticMarkup(
    createElement(ReportObservation, {
      payload: {
        kind: 'Returned',
        cargo: { metal: '0', crystal: '0', deuterium: '0' },
        route_observation: {
          angle: 3,
          observed_at: Date.parse('2026-12-13T17:23:50Z'),
          completed,
          fixes,
          tile,
        },
      },
    }),
  )
}
it('explains the reading, contribution and next decision instead of reporting an empty cargo hold', () => {
  const html = report([3])
  expect(html).toContain('You mapped angle 3')
  expect(html).toContain('2026-12-13T17:23:50.000Z')
  expect(html).toContain('2.5 percentage points')
  expect(html).toContain('shared chart')
  expect(html).not.toContain('Delivered resources')
})
it('credits both angles only when the tile actually mapped them', () => {
  const both = report([3, 4], true, 'used')
  expect(both).toContain('angles 3 and 4')
  expect(both).toContain('5 percentage points')
  const late = report([], true, 'returned')
  expect(late).toContain('already mapped')
  expect(late).toContain('back in your inventory')
  expect(late).not.toContain('You added')
})
it('avoids claiming an observation or credit on recall', () => {
  const html = report([], false)
  expect(html).toContain('Probe recalled')
  expect(html).not.toContain('2026-12-13T17:23:50.000Z')
  expect(html).not.toContain('You added')
})
