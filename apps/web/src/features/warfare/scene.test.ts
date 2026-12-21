import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { validate } from '../../client-model/schema'
import { MissionStory } from '../salvage/mission-story'
import type { Briefing } from '../salvage/actions'
import { Warfare } from './scene'

const vigil = { galaxy: 1, system: 52, position: 7 }
const ash = {
  name: 'Ash Depot',
  coordinates: { galaxy: 1, system: 92, position: 8 },
  arrival: null,
}
const render = (arrival: number | null) => {
  const data = validate<Briefing>('S001SalvageBriefing', {
    relief_claimed: true,
    relief_open: true,
    field: null,
    rich: null,
    field_available: false,
    rich_available: false,
    first_angle: 1,
    fixes: [],
    artifacts: [],
    leads: [],
    window_remaining_ms: 60_000,
    recruitment: {
      alliance: '00000000-0000-4000-8000-000000000001',
      name: 'Sons of the Last Sun',
      tag: 'SONS',
      vigil,
      bell: true,
      address: null,
      membership: 'none',
      invitation: 'salvage',
      report: null,
      accessions: [],
      orders: null,
      service: null,
    },
    warfare: {
      sons: false,
      vigil,
      bell: true,
      threat: null,
      last: null,
      depot: ash,
      depots: [
        ash,
        {
          name: 'Ember Depot',
          coordinates: { galaxy: 1, system: 11, position: 6 },
          arrival,
        },
      ],
    },
  })
  return renderToStaticMarkup(
    createElement(MissionStory, {
      children: createElement(Warfare, {
        data,
        universe: 'Andromeda',
        origin: 'home',
      }),
    }),
  )
}

it('accepts both chapters and shows each depot without suggesting a scheduled order already flew', () => {
  const waiting = render(null)
  expect(waiting).toContain('Ember Depot [1:11:6]')
  expect(waiting).toContain('Ash Depot [1:92:8]')
  expect(waiting).not.toContain('Convoy due')
  const launched = render(Date.parse('2026-12-16T15:23:12Z'))
  expect(launched.match(/Convoy due/g)).toHaveLength(1)
  expect(launched).toContain('2026-12-16T15:23:12.000Z')
})
