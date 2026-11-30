import { expect, it } from 'vitest'
import { toggleReportSelection } from './report-selection'

it('selects and deselects inclusive ranges in current display order without changing other selections', () => {
  const order = ['d', 'b', 'c', 'a']
  const initial = new Set(['outside', 'd'])
  const selected = toggleReportSelection(initial, order, 'c', true, 'd')
  expect([...selected]).toEqual(['outside', 'd', 'b', 'c'])
  expect([...initial]).toEqual(['outside', 'd'])
  expect([...toggleReportSelection(selected, order, 'd', false, 'c')]).toEqual([
    'outside',
  ])
  expect([...toggleReportSelection(new Set(), order, 'b', true, 'a')]).toEqual([
    'b',
    'c',
    'a',
  ])
})

it('toggles only the clicked row without an anchor or when the anchor was filtered out', () => {
  for (const anchor of [null, 'missing']) {
    expect([
      ...toggleReportSelection(
        new Set(['a']),
        ['a', 'b', 'c'],
        'c',
        true,
        anchor,
      ),
    ]).toEqual(['a', 'c'])
  }
})
