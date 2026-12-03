import { expect, it } from 'vitest'
import { chatTokens, sharedReportLabel, snippetText } from './chat-links'
import type { SharedReport } from '../../adapters/report-sharing'
const origin = 'https://orbit.example'
const parse = (text: string) => chatTokens(text, origin, 'Andromeda')
it('preserves debris targets, coordinates and emphasis, and names same-universe report links', () => {
  const id = '12345678-1234-1234-1234-1234567890ab'
  const tokens = parse(
    `**Debris**: ${origin}/u/andromeda/location/1:2:3?target=debris, *check [2:3:4]* ${origin}/reports/shared/${id}.`,
  )
  expect(tokens).toContainEqual({
    type: 'coordinate',
    at: { galaxy: 1, system: 2, position: 3 },
    target: 'debris',
  })
  expect(snippetText(tokens)).toBe(
    'Debris: [1:2:3], check [2:3:4] Shared report.',
  )
  expect(
    parse(origin + '/u/andromeda/b/' + id + '/reports/' + id)[0],
  ).toMatchObject({ type: 'private', id })
  for (const url of [
    'https://other.example/u/andromeda/location/1:2:3',
    origin + '/u/other/location/1:2:3',
  ])
    expect(parse(url)).toEqual([{ type: 'text', text: url }])
})
it('derives report link coordinates only from the disclosed observation', () => {
  const report: SharedReport = {
    report: 'r',
    observed_at: 1,
    player_names: {},
    options: { include_coordinates: false, include_identity: false },
    payload: {
      kind: 'Espionage',
      target: { coordinates: { galaxy: 1, system: 3, position: 6 } },
    },
  }
  expect(sharedReportLabel(report)).toBe('Espionage report')
  expect(
    sharedReportLabel({
      ...report,
      options: { ...report.options, include_coordinates: true },
    }),
  ).toBe('Espionage report at [1:3:6]')
})
