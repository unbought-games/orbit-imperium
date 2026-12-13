import { expect, it } from 'vitest'
import { tutorialFixture } from '../../test-support/tutorial'
import {
  personalSiteStatus,
  siteDispatchDraft,
  siteLocation,
  sitesAtPosition,
} from './galaxy-sites-model'

it('keeps available and busy sites at their exact coordinates until retirement', () => {
  const data = tutorialFixture(true)
  const [site, peer] = data.sites
  const coordinates = site.site.destination.coordinates
  site.site.retired = false
  peer.site.retired = false
  site.busy = false
  expect(personalSiteStatus(site)).toBe('Available')
  expect(sitesAtPosition(data, coordinates)).toEqual([site, peer])
  for (const key of ['galaxy', 'system', 'position'] as const) {
    expect(
      sitesAtPosition(data, { ...coordinates, [key]: coordinates[key] + 1 }),
    ).toEqual([])
  }
  expect(sitesAtPosition(null, coordinates)).toEqual([])
  expect(siteLocation(site)).toEqual({
    ...coordinates,
    site: site.site.destination.selection.id,
  })

  site.busy = true
  expect(personalSiteStatus(site)).toBe('Mission in progress')
  expect(sitesAtPosition(data, coordinates)).toEqual([site, peer])

  // The fleet can still be returning when the site retires.
  site.site.retired = true
  expect(sitesAtPosition(data, coordinates)).toEqual([peer])
  expect(data.sites).toEqual([site, peer])
})

it('omits previously completed sites when Galaxy opens with saved history', () => {
  const data = tutorialFixture(true)
  for (const { site } of data.sites) {
    expect(sitesAtPosition(data, site.destination.coordinates)).toEqual([])
  }
})

it('prepares the exact private site and recommended ships without exposing unavailable attack actions', () => {
  const site = tutorialFixture(true).sites[0]
  site.site.retired = false
  site.busy = false
  expect(siteDispatchDraft(site, 'origin')).toEqual({
    origin: 'origin',
    mission: 'Attack',
    coordinates: site.site.destination.coordinates,
    target: { type: 'Site', selection: site.site.destination.selection },
    ships: Object.fromEntries(
      site.recommended_ships.map((ship) => [ship, '1']),
    ),
  })
  site.busy = true
  expect(siteDispatchDraft(site, 'origin')).toBeNull()
  site.busy = false
  site.site.retired = true
  expect(siteDispatchDraft(site, 'origin')).toBeNull()
})
