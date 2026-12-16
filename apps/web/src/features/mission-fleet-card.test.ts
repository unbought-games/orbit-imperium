import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { PreparedLinkContext } from '../test-support/prepared-link-context'
import {
  fleetPresentationFixture,
  fleetFixtureTime as now,
} from '../test-support/fleet-presentation'
import { MissionFleetCardPresentation } from './mission-fleet-card'

it('shows the normal survivor return from each current attack snapshot until resolution', () => {
  const { fleet, body, view } = fleetPresentationFixture()
  const render = (time = now) =>
    renderToStaticMarkup(
      createElement(PreparedLinkContext, {
        children: createElement(MissionFleetCardPresentation, {
          view,
          fleet,
          origin: body.id,
          detail: false,
          now: time,
          tutorial: null,
          universeName: 'Andromeda Prime',
        }),
      }),
    )
  fleet.leg = 'Outbound'
  fleet.can_recall = true
  expect(render()).not.toContain('Survivors expected home')
  fleet.intent.mission = 'Attack'
  expect(render()).toContain('Survivors expected home')
  expect(render()).toContain('2026-11-01T12:20:10.000Z')
  fleet.attack_group = 'allies'
  fleet.due_at += 60_000
  expect(render(now + 20000)).toContain('2026-11-01T12:21:10.000Z')
  expect(render(fleet.due_at)).not.toContain('Survivors expected home')
  fleet.leg = 'Returning'
  fleet.due_at = now + 40_000
  expect(render()).not.toContain('Survivors expected home')
  expect(render().replace(/<[^>]+>/g, '')).toContain('Home in 40s')
})
