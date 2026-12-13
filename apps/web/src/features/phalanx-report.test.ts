import { createElement } from 'react'
import { expect, it } from 'vitest'
import { renderToStaticMarkup } from 'react-dom/server'
import { PreparedLinkContext } from '../test-support/prepared-link-context'
import { ReportObservation } from './report-observation'
import { PhalanxReport } from './phalanx-report'
import type { components } from '../contracts'
const endpoint = {
  kind: 'Planet' as const,
  body: 'target',
  coordinates: { galaxy: 1, system: 10, position: 2 },
}
const observation: components['schemas']['PhalanxReport4'] = {
  version: 'V1',
  report: {
    id: 'report',
    at: 1793667600000,
    source: { ...endpoint, kind: 'Moon' },
    target: endpoint,
    cost: '5000000000',
    rows: [],
  },
}
it('renders an empty paid observation without claiming the absence of hidden fleets', () => {
  const html = renderToStaticMarkup(
    createElement(PhalanxReport, { observation }),
  )
  expect(html).toContain('No visible movements were observed')
  expect(html).toContain('Hidden movements are not disclosed')
  expect(html).toContain('5,000')
  expect(html).toContain('does not update')
})
it('uses historical owner names and exactly the supplied deadline', () => {
  const html = renderToStaticMarkup(
    createElement(PhalanxReport, {
      observation: {
        ...observation,
        report: {
          ...observation.report,
          rows: [
            {
              kind: 'Missile',
              attacker: { id: 'owner', name: 'Historical name' },
              source: endpoint.coordinates,
              target: endpoint,
              count: '8',
              deadline: { kind: 'Impact', at: 1793667660000 },
            },
          ],
        },
      },
    }),
  )
  expect(html).toContain('Historical name')
  expect(html).toContain('Impact:')
  expect(html).not.toContain('Arrival:')
  expect(html).not.toContain('Return:')
})

it('orders older observations by the saved deadline with stable ties and no mutation', () => {
  const fleet: Omit<
    Extract<components['schemas']['PhalanxRow4'], { kind: 'Fleet' }>,
    'deadline'
  > = {
    kind: 'Fleet',
    mission: 'Transport',
    phase: 'Outbound',
    owner: { id: 'owner', name: 'Sender' },
    endpoints: {
      original_origin: endpoint,
      effective_origin: endpoint,
      original_destination: observation.report.source,
      effective_destination: observation.report.source,
    },
    ships: [{ ship_type: 'LargeCargo', count: '1' }],
  }
  const at = observation.report.at
  const rows: components['schemas']['PhalanxRow4'][] = [
    { ...fleet, deadline: { kind: 'Return', at: at + 122000 } },
    {
      ...fleet,
      mission: 'Hold',
      phase: 'Holding',
      deadline: { kind: 'HoldEnd', at: at + 117000 },
    },
    {
      kind: 'Missile',
      attacker: { id: 'other', name: 'Visitor' },
      source: endpoint.coordinates,
      target: endpoint,
      count: '2',
      deadline: { kind: 'Impact', at: at + 117000 },
    },
    {
      ...fleet,
      mission: 'Attack',
      deadline: { kind: 'Arrival', at: at + 106000 },
    },
  ]
  const html = renderToStaticMarkup(
    createElement(PhalanxReport, {
      observation: { ...observation, report: { ...observation.report, rows } },
    }),
  )
  expect(html.match(/(?:Arrival|Return|Impact|Hold ends):/g)).toEqual([
    'Arrival:',
    'Hold ends:',
    'Impact:',
    'Return:',
  ])
  expect(rows.map((row) => row.deadline.kind)).toEqual([
    'Return',
    'HoldEnd',
    'Impact',
    'Arrival',
  ])
})

it('links recorded movement endpoints in the selected body’s Galaxy, even after a redirect', () => {
  const moon = {
    kind: 'Moon',
    body: 'remote',
    coordinates: { galaxy: 1, system: 17, position: 6 },
  } as const
  const debris = {
    kind: 'Debris',
    body: null,
    coordinates: { galaxy: 1, system: 5, position: 3 },
  } as const
  const parent = { ...moon, kind: 'Planet', body: 'parent' } as const
  const rows: components['schemas']['PhalanxRow4'][] = [
    {
      kind: 'Fleet',
      owner: { id: 'owner', name: 'Surveyor' },
      mission: 'Harvest',
      phase: 'Returning',
      endpoints: {
        original_origin: moon,
        effective_origin: parent,
        effective_destination: debris,
        original_destination: debris,
      },
      ships: [{ ship_type: 'Recycler', count: '1' }],
      deadline: { kind: 'Return', at: observation.report.at + 60000 },
    },
  ]
  const html = renderToStaticMarkup(
    createElement(PreparedLinkContext, {
      children: createElement(ReportObservation, {
        origin: 'selected-moon',
        payload: {
          kind: 'Phalanx',
          observation: {
            ...observation,
            report: { ...observation.report, target: parent, rows },
          },
        },
      }),
    }),
  )
  const path = `/u/andromeda-prime/b/selected-moon/galaxy?galaxy=1&system=`
  const links = Array.from(html.matchAll(/href="([^"]+)"/g), (m) =>
    m[1].replaceAll('&amp;', '&'),
  )
  expect(links).toEqual([
    path + '10&position=2&target=moon',
    path + '17&position=6',
    path + '5&position=3&target=debris',
    path + '17&position=6',
    path + '17&position=6&target=moon',
    path + '5&position=3&target=debris',
  ])
})
