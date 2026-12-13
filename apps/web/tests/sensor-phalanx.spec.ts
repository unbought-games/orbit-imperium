import { expectFleetPageFits } from './fixtures/fleet-layout'
import { readFileSync } from 'node:fs'
import { test, expect } from './fixtures/test'
import {
  installGameFixture,
  body,
  binding,
  id,
  routeWorld,
  fixtureReportContext,
  matchesFixtureGameplay,
} from './fixtures/game'
import { withFixtureResponse, withReportResponse } from './fixtures/responses'
import { withGalaxyResponse } from './fixtures/galaxy'
import { diagnosticScreenshot } from './fixtures/diagnostic-screenshot'
import type { components } from '../src/contracts'
type S = components['schemas']
const now = 1793667600000
const moon: S['BodyV3'] = {
  ...body,
  id: id(80),
  kind: 'Moon',
  diameter_km: 8366,
  inventories: [{ item: { kind: 'Ship', id: 'EspionageProbe' }, count: '1' }],
  levels: { ...body.levels, LunarBase: 1, SensorPhalanx: 3 },
  amounts: {
    metal: '100000000000',
    crystal: '100000000000',
    deuterium: '10000000000',
  },
  moon: { parent: body.id, created_at: now },
  fields: 10,
  fields_used: 4,
  fields_reserved: 0,
}
const catalog = JSON.parse(readFileSync('rules/mvp-v1-slice-13.json', 'utf8'))
  .catalog as S['CatalogEntry3'][]
for (const e of catalog)
  if (e.key.id === 'SensorPhalanx') {
    e.enabled = true
    e.body_kinds = ['Moon']
    e.requirements = [{ type: 'BodyBuilding', building: 'LunarBase', level: 1 }]
  }
const bound = (request_id: string, data: unknown) => ({
  protocol: 4,
  binding,
  request_id,
  viewer_revision: '1',
  sampled_at: now,
  as_of_ms: now,
  data,
})
for (const width of [390]) {
  test.describe(`phalanx at ${width}`, () => {
    test.use({ viewport: { width, height: 900 }, reducedMotion: 'reduce' })
    // Regression: navigation and historical report refresh must never buy an observation.
    test('explicit paid scan opens immutable receipt report', async ({
      page,
    }) => {
      await installGameFixture(page, {
        protocol: 4,
        bodies: [body, moon],
        catalog,
        sampledAt: now,
        missions: {
          fleets: [],
          incoming: [],
          score_value_micro: '0',
          fleet_slots: '1',
        },
        extraCapabilities: ['Reports', 'ScanPlanet', 'Espionage'],
      })
      const target = {
        coordinates: { ...body.coordinates, position: 3 },
        body: {
          id: id(81),
          kind: 'Planet' as const,
          name: 'Quiet Horizon',
          owner: id(82),
          activity: { type: 'None' as const },
          inactivity: 'Active' as const,
          vacation: false,
          espionage_eligible: true,
        },
        debris: null,
      }
      await routeWorld(page, async (route) => {
        const r = route.request().postDataJSON()
        if (r.type !== 'Galaxy') return route.fallback()
        await route.fulfill({
          json: bound(r.context.request_id, {
            galaxy: 1,
            system: 371,
            observed_at: now,
            positions: Array.from({ length: 15 }, (_, i) =>
              i === 2
                ? target
                : {
                    coordinates: { galaxy: 1, system: 371, position: i + 1 },
                    body: null,
                    debris: null,
                  },
            ),
          }),
        })
      })
      let scans = 0
      await page.route('**/commands', async (route) => {
        const pair = route.request().postDataJSON()
        if (
          !matchesFixtureGameplay(pair) ||
          pair.gameplay.command.type !== 'World' ||
          pair.gameplay.command.action.type !== 'ScanPlanet'
        )
          return route.fallback()
        const e = pair.gameplay
        scans++
        expect(pair.gameplay.command.action).toEqual({
          type: 'ScanPlanet',
          source_moon: moon.id,
          target_planet: id(81),
        })
        expect(pair.presence.command).toMatchObject({
          action: { body: moon.id },
        })
        // A stale local balance may let the player attempt another scan;
        // a server rejection must preserve access to the earlier paid result.
        if (scans === 2) {
          await route.fulfill({
            json: {
              protocol: 4,
              binding,
              command_id: e.command_id,
              admitted_at: now,
              executed_at: now,
              status: 'Rejected',
              code: 'InsufficientResources',
            },
          })
          return
        }
        await route.fulfill({
          json: {
            protocol: 4,
            binding,
            command_id: e.command_id,
            admitted_at: now,
            executed_at: now,
            status: 'Committed',
            result_ids: [id(90)],
            minimum_viewer_revision: '1',
          },
        })
      })
      const source: S['PhalanxEndpoint4'] = {
        coordinates: body.coordinates,
        kind: 'Moon',
        body: moon.id,
      }
      const destination: S['PhalanxEndpoint4'] = {
        coordinates: target.coordinates,
        kind: 'Planet',
        body: id(81),
      }
      const remote: S['PhalanxEndpoint4'] = {
        coordinates: { galaxy: 1, system: 370, position: 8 },
        kind: 'Moon',
        body: id(84),
      }
      const preview = {
        kind: 'Phalanx',
        at: now,
        source,
        target: destination,
        target_name: target.body.name,
        target_player_name: 'Atlas',
        cost: '5000000000',
      } satisfies S['ReportPreview4']
      const observation: S['PhalanxReport4'] = {
        version: 'V1',
        report: {
          id: id(90),
          at: now,
          source,
          target: destination,
          target_name: preview.target_name,
          target_player_name: preview.target_player_name,
          cost: preview.cost,
          rows: [
            ...[87, 100, 122, 117, 106, 112].map(
              (seconds): S['PhalanxRow4'] => ({
                kind: 'Fleet',
                owner: { id: id(83), name: 'Historical Commander' },
                mission: 'Attack',
                phase: 'Outbound',
                endpoints: {
                  original_origin: remote,
                  effective_origin: remote,
                  original_destination: destination,
                  effective_destination: destination,
                },
                ships: [
                  { ship_type: 'LightFighter', count: '123' },
                  { ship_type: 'SmallCargo', count: '45' },
                ],
                deadline: { kind: 'Arrival', at: now + seconds * 1000 },
              }),
            ),
            {
              kind: 'Missile',
              attacker: { id: id(83), name: 'Historical Commander' },
              source: remote.coordinates,
              target: destination,
              count: '8',
              deadline: { kind: 'Impact', at: now + 90000 },
            },
            {
              kind: 'Fleet',
              owner: { id: id(82), name: 'Atlas' },
              mission: 'Transport',
              phase: 'Returning',
              endpoints: {
                original_origin: destination,
                effective_origin: destination,
                original_destination: remote,
                effective_destination: remote,
              },
              ships: [{ ship_type: 'LargeCargo', count: '17' }],
              deadline: { kind: 'Return', at: now + 3600000 },
            },
          ],
        },
      }
      await page.route(`*://*/v1/**/reports/${id(90)}`, async (route) => {
        const r = fixtureReportContext(route, id(90))
        await route.fulfill({
          json: bound(r.request_id, {
            header: {
              id: id(90),
              kind: 'Phalanx',
              preview,
              observed_at: now,
              read: true,
              hidden: false,
            },
            payload: { kind: 'Phalanx', observation },
          }),
        })
      })
      await withGalaxyResponse(page, () =>
        page.goto(`/u/andromeda/b/${moon.id}/galaxy`),
      )
      await expect(
        page.getByRole('region', { name: 'Galaxy browser' }),
      ).toBeVisible()
      const spy = page.getByRole('button', { name: 'Spy on Quiet Horizon' })
      await expect(spy).toBeVisible()
      await expect(spy).toBeEnabled()
      await expect(
        page.getByRole('button', { name: 'Scan planet', exact: true }),
      ).toHaveCount(0)
      await page
        .getByRole('button', { name: 'Actions for [1:371:3]', exact: true })
        .press('Enter')
      await page
        .getByRole('menuitem', { name: 'Scan planet', exact: true })
        .click()
      const dialog = page.getByRole('dialog', {
        name: 'Sensor Phalanx',
        exact: true,
      })
      await expect(dialog).toContainText('Range 8 systems')
      expect(scans).toBe(0)
      await expect(
        dialog.getByRole('button', {
          name: 'Scan — spend 5,000 deuterium',
          exact: true,
        }),
      ).toBeInViewport()
      await diagnosticScreenshot(page, {
        path: `test-results/phalanx-scan-${width}x900.png`,
        fullPage: true,
      })
      const scanResponse = (r: import('@playwright/test').Response) =>
        r.request().method() === 'POST' &&
        r.url().endsWith('/commands') &&
        r.request().postDataJSON().gameplay?.command.action.type ===
          'ScanPlanet'
      await withFixtureResponse(page, scanResponse, () =>
        dialog
          .getByRole('button', {
            name: 'Scan — spend 5,000 deuterium',
            exact: true,
          })
          .click(),
      )
      await expect(
        dialog.getByRole('link', { name: 'Open saved scan' }),
      ).toBeVisible()
      expect(scans).toBe(1)
      await withFixtureResponse(page, scanResponse, () =>
        dialog
          .getByRole('button', { name: 'Scan again — spend 5,000 deuterium' })
          .click(),
      )
      await expect(dialog.getByRole('alert')).toBeVisible()
      await expect(
        dialog.getByRole('link', { name: 'Open saved scan' }),
      ).toBeVisible()
      await diagnosticScreenshot(page, {
        path: `test-results/phalanx-rescan-rejected-${width}x900.png`,
        fullPage: true,
      })
      expect(scans).toBe(2)
      await withReportResponse(page, id(90), () =>
        dialog.getByRole('link', { name: 'Open saved scan' }).click(),
      )
      const report = page.getByRole('region', { name: 'Report observation' })
      await expect(report).toContainText('Historical Commander')
      await expect(report).toContainText('123')
      // Real wheel input catches leaked modal locks that scrollIntoView bypasses.
      const footer = report.getByText('Deadlines and ship counts')
      await expect(footer).not.toBeInViewport()
      await page.mouse.move(width / 2, 400)
      await page.mouse.wheel(0, 5000)
      await expect(footer).toBeInViewport({ ratio: 1 })
      expect(scans).toBe(2)
      await diagnosticScreenshot(page, {
        path: `test-results/phalanx-report-${width}x900.png`,
        fullPage: true,
      })
      await withReportResponse(page, id(90), () => page.reload())
      await expect(report).toContainText('historical observation')
      expect(scans).toBe(2)
      await expectFleetPageFits(page, [390, 1440])
      const moonLink = report.getByRole('link', {
        name: 'View Moon [1:371:12] in galaxy',
      })
      await withGalaxyResponse(page, () => moonLink.click())
      await expect(
        page.getByRole('region', { name: 'Galaxy browser' }),
      ).toBeVisible()
      const galaxy = new URL(page.url())
      expect(galaxy.pathname).toBe(`/u/andromeda/b/${moon.id}/galaxy`)
      expect(Object.fromEntries(galaxy.searchParams)).toEqual({
        galaxy: '1',
        system: '371',
        position: '12',
        target: 'moon',
      })
      expect(scans).toBe(2)
      await page.route('**/progression-options', async (route) => {
        const { context, request } = route.request().postDataJSON()
        await route.fulfill({
          json: {
            ...bound(context.request_id, undefined),
            request,
            terms_hash: 'b'.repeat(64),
            estimates: null,
            blockers: [],
            terms: {
              type: 'Building',
              profile_hash: 'a'.repeat(64),
              body: moon.id,
              building: 'SensorPhalanx',
              action: 'Upgrade',
              source_level: 3,
              target_level: 4,
              paid: {
                metal: '160000000000',
                crystal: '320000000000',
                deuterium: '160000000000',
              },
              duration_ms: 691110000,
              formula: 'BuildingRedesign2011',
              facilities: [{ building: 'RoboticsFactory', level: 0 }],
              required_energy: '0',
              reserve_fields: 1,
            },
          },
        })
      })
      await withFixtureResponse(
        page,
        (r) => r.url().endsWith('/progression-options'),
        () => page.goto(`/u/andromeda/b/${moon.id}/facilities/sensor-phalanx`),
      )
      await expect(
        page.getByRole('region', { name: 'Phalanx scanning' }),
      ).toContainText('8 systems')
      await diagnosticScreenshot(page, {
        path: `test-results/phalanx-facility-${width}x900.png`,
        fullPage: true,
      })
    })
  })
}
