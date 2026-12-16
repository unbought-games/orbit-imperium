import { chooseMobileFolder, folderPicker } from '../fixtures/mobile-mail'
import { id } from '../../src/test-support/bootstrap'
import { fleetPresentationFixture } from '../../src/test-support/fleet-presentation'
import { expect, test, type Page } from './fixture'
import type {} from './report-triage.scenario'

test.use({ hasTouch: true, viewport: { width: 320, height: 740 } })

async function addOutboundFleets(page: Page) {
  await expect(
    page.getByRole('link', { name: 'Espionage report', exact: true }),
  ).toHaveCount(2)
  const { fleet, moon } = fleetPresentationFixture()
  await page.evaluate(
    async ({ fleet, moon, owner, second }) => {
      const { headers, model, view } = window.reportTriage
      const report = headers.find((header) => header.kind === 'Espionage')!
      report.preview = {
        kind: 'Espionage',
        target: {
          body: moon.id,
          owner,
          kind: 'Moon',
          coordinates: moon.coordinates,
          name: 'Luna Observatory',
        },
      }
      report.preview.resources = {
        visibility: 'Known',
        value: {
          metal: '865000000000',
          crystal: '470000000000',
          deuterium: '451175000000',
        },
      }
      report.preview.defenses = { visibility: 'Known', value: [] }
      view.missions.fleets = [
        {
          ...fleet,
          intent: {
            ...fleet.intent,
            origin: view.bodies[0].id,
            destination: {
              type: 'Body',
              id: moon.id,
              expected_kind: 'Moon',
              expected_owner: owner,
            },
          },
          origin: view.bodies[0].coordinates,
          leg: 'Outbound',
          launched_at: view.sampled_at - 60_000,
          due_at: view.sampled_at + 60_000,
          duration_ms: 120_000,
          can_recall: true,
        },
      ]
      view.missions.fleets.push({ ...view.missions.fleets[0], id: second })
      view.viewer_revision = '2'
      await model.refresh('2')
    },
    { fleet, moon, owner: id(9), second: id(31) },
  )
  await expect(
    page.getByRole('link', { name: /^Espionage report · Luna Observatory/ }),
  ).toHaveAccessibleDescription('Unread Fleet en route')
  await expect(
    page.getByRole('link', { name: 'Espionage report', exact: true }),
  ).not.toHaveAccessibleDescription(/Unread/)
}

const fleetLink = (page: Page) =>
  page.getByRole('link', { name: 'Fleet en route · Open Fleets' })
const fleetPath = '/u/andromeda/b/' + id(5) + '/fleets'

test('the Reports badge opens Fleets for the selected body from the keyboard', async ({
  page,
  mount,
}) => {
  await mount('report-triage')
  await addOutboundFleets(page)
  await page
    .getByRole('link', { name: /^Espionage report · Luna Observatory/ })
    .focus()
  await page.keyboard.press('Tab')
  await expect(fleetLink(page)).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByLabel('Opened route')).toHaveText(fleetPath)
})

test('a tap on the mixed Inbox badge reaches Fleets through the report row hit area', async ({
  page,
  mount,
}) => {
  await mount('report-triage')
  await addOutboundFleets(page)
  await chooseMobileFolder(page, 'All types')
  await expect(folderPicker(page)).toHaveAccessibleName('Choose folder, Inbox')
  await fleetLink(page).tap()
  await expect(page.getByLabel('Opened route')).toHaveText(fleetPath)
})

test('the All types espionage row shows the outbound fleet until it arrives', async ({
  page,
  mount,
}) => {
  await mount('report-triage')
  await addOutboundFleets(page)
  await chooseMobileFolder(page, 'All types')
  await expect(folderPicker(page)).toHaveAccessibleName('Choose folder, Inbox')
  const report = page.getByRole('link', {
    name: 'Espionage report · Luna Observatory (Moon) [1:15:7] · Unread',
    exact: true,
  })
  const row = page.getByRole('article').filter({ has: report })
  const badge = row.getByText('Fleet en route', { exact: true })
  await expect(badge).toBeVisible()
  await expect(report).toHaveAccessibleDescription('Fleet en route')

  const geometry = await page.getByRole('article').evaluateAll((rows) =>
    rows.map((row) => {
      const box = row.getBoundingClientRect()
      const archive = row
        .querySelector('button[aria-label="Archive report"]')!
        .getBoundingClientRect()
      const time = row.querySelector('time')!.getBoundingClientRect()
      return {
        height: box.height,
        left: box.left,
        right: box.right,
        width: innerWidth,
        delta: archive.top + archive.height / 2 - box.top - box.height / 2,
        timeTop: time.top - box.top,
        timeRight: box.right - time.right,
        clearance: archive.top - time.bottom,
      }
    }),
  )
  const heights = geometry.map((row) => row.height)
  expect(Math.max(...heights)).toBeGreaterThan(Math.min(...heights))
  for (const row of geometry) {
    expect(row.height).toBeGreaterThanOrEqual(88)
    expect(row.left).toBe(0)
    expect(row.right).toBe(row.width)
    expect(Math.abs(row.delta)).toBeLessThanOrEqual(1)
    expect(row.timeTop).toBeGreaterThanOrEqual(0)
    expect(row.timeTop).toBeLessThanOrEqual(8)
    expect(row.timeRight).toBeGreaterThanOrEqual(0)
    expect(row.timeRight).toBeLessThanOrEqual(12)
    expect(row.clearance).toBeGreaterThanOrEqual(0)
  }

  await page.evaluate(() => window.reportTriage.advance(60_000))
  await expect(badge).toHaveCount(0)
  await expect(report).toBeVisible()
})
