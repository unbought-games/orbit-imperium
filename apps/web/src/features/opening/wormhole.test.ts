import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { Wormhole } from './wormhole'

it('only shows ejected wreckage during salvage and preserves the signal clue', () => {
  const exposure = (salvage: boolean) =>
    renderToStaticMarkup(createElement(Wormhole, { salvage }))
  expect(exposure(false)).not.toContain('Pieces of wreckage')
  const active = exposure(true)
  expect(active).toContain('Pieces of wreckage tumble out of the wormhole.')
  expect(active).toContain('The red points on opposite edges flash in sync.')
})
