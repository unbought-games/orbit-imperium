import { observesOrbitApi } from './fixtures/api-diagnostics'
import { test, expect } from './fixtures/test'
import {
  installGameFixture,
  binding,
  id,
  body,
  fixtureReportPath,
  fixtureReportContext,
  matchesFixtureGameplay,
} from './fixtures/game'
import type { Page } from '@playwright/test'
import { fixtureRoutePath } from './fixtures/navigation'
import { reportPath } from './fixtures/report-path'
import {
  withFixtureResponse,
  withFixtureResponseStatus,
  withReportListResponse,
  withReportResponse,
  withBootstrapResponse,
} from './fixtures/responses'

const reportId = id(70)
const token = id(75)
const payload = {
  kind: 'Espionage',
  observed_at: 1792692000000,
  target: {
    body: id(80),
    coordinates: { galaxy: 1, system: 2, position: 3 },
    owner: id(9),
    kind: 'Planet',
  },
  resources: {
    visibility: 'Known',
    value: { metal: '100000000', crystal: '200000000', deuterium: '300000000' },
  },
  fleet: { visibility: 'Unknown' },
  defenses: { visibility: 'Unknown' },
  buildings: { visibility: 'Unknown' },
  research: { visibility: 'Unknown' },
  activity: { type: 'None' },
  counterespionage: { probability_ppm: 0, detected: false },
}
const shared = {
  report: reportId,
  observed_at: payload.observed_at,
  options: { include_identity: false, include_coordinates: false },
  player_names: { 'participant-1': 'Player 1' },
  payload: { ...payload, target: { owner: 'participant-1', kind: 'Planet' } },
}
test('public report is readable without game initialization', async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 1000 })
  const requests: string[] = []
  page.on('request', (request) => {
    if (observesOrbitApi(new URL(request.url()))) requests.push(request.url())
  })
  let revoked = false
  const documentPath = `/reports/shared/${token}`
  await page.route('**' + documentPath, async (route) => {
    const response = await route.fetch()
    const initial =
      '<script id="printed-report" type="application/json">' +
      JSON.stringify(revoked ? null : shared) +
      '</script>'
    await route.fulfill({
      response,
      status: revoked ? 404 : 200,
      body: (await response.text())
        .replace(
          '<title>Orbit Imperium</title>',
          '<title>Shared espionage report · Orbit Imperium</title>',
        )
        .replace('</body>', initial + '</body>'),
    })
  })
  await withFixtureResponse(
    page,
    (r) => new URL(r.url()).pathname === documentPath,
    () => page.goto(documentPath),
  )
  await expect(
    page.getByRole('heading', { name: 'Shared report', exact: true }),
  ).toBeVisible()
  await expect(page).toHaveTitle('Shared espionage report · Orbit Imperium')
  await expect(page.getByText('Player 1', { exact: true })).toBeVisible()
  await expect(
    page.getByRole('heading', {
      name: /^(Stationed ships|Defenses|Buildings|Research)$/,
    }),
  ).toHaveCount(0)
  await expect(page.getByText('100', { exact: true })).toBeVisible()
  await expect(page.locator('a[href^="/alliances/"]')).toHaveCount(0)
  expect(requests).toEqual([])
  for (const width of [390, 1440]) {
    await page.setViewportSize({ width, height: 1000 })
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBeLessThanOrEqual(width)
  }
  revoked = true
  await withFixtureResponseStatus(
    page,
    (response) => new URL(response.url()).pathname === documentPath,
    () => page.reload(),
    404,
  )
  await expect(page.getByRole('alert')).toContainText(
    'This public link is unavailable',
  )
  await expect(
    page.getByRole('button', { name: 'Retry', exact: true }),
  ).toBeVisible()
  await expect(
    page.getByRole('heading', { name: 'Resources', exact: true }),
  ).toHaveCount(0)
  expect(requests).toEqual([])
})

const preview = {
  kind: 'Espionage',
  target: { ...payload.target, name: 'Copper Horizon' },
}

async function openSharingDetail(page: Page) {
  let active = true
  let hidden = false
  let starred = true
  let revision = 1
  await installGameFixture(page, {
    protocol: 4,
    extraCapabilities: ['Reports'],
    viewerRevision: () => String(revision),
  })
  await page.route(
    (url) => url.pathname === fixtureReportPath(reportId),
    async (route) => {
      const context = fixtureReportContext(route, reportId)
      await route.fulfill({
        json: {
          protocol: 4,
          binding,
          request_id: context.request_id,
          viewer_revision: String(revision),
          sampled_at: Date.now(),
          as_of_ms: Date.now(),
          data: {
            header: {
              id: reportId,
              kind: 'Espionage',
              observed_at: payload.observed_at,
              read: true,
              hidden,
              starred,
              shared: active,
              preview,
            },
            payload: { ...payload, target: preview.target },
          },
        },
      })
    },
  )
  const actions: string[] = []
  await page.route(
    (url) =>
      url.pathname ===
      `/v1/universes/${binding.universe}/reports/${reportId}/share`,
    async (route) => {
      if (route.request().method() !== 'POST') return route.fallback()
      const { action, context } = route.request().postDataJSON()
      expect(context.binding).toEqual(binding)
      expect(route.request().headers()['x-csrf-token']).toBeTruthy()
      actions.push(action.type)
      if (action.type === 'Revoke') {
        active = false
        revision++
      } else if (action.type !== 'Create') return route.fallback()
      await route.fulfill({
        json: {
          token: active ? token : null,
          options: active ? shared.options : null,
          viewer_revision: String(revision),
          header: {
            id: reportId,
            kind: 'Espionage',
            observed_at: payload.observed_at,
            read: true,
            hidden,
            starred,
            shared: active,
            preview,
          },
        },
      })
    },
  )
  const starCommands: boolean[] = []
  await page.route(
    (url) => url.pathname === `/v1/universes/${binding.universe}/commands`,
    async (route) => {
      if (route.request().method() !== 'POST') return route.fallback()
      const pair = route.request().postDataJSON()
      if (!matchesFixtureGameplay(pair)) return route.fallback()
      const envelope = pair.gameplay
      const action = envelope.command.action
      expect(['SetReportStarred', 'SetReportHidden']).toContain(action.type)
      expect(action.report).toBe(reportId)
      if (action.type === 'SetReportStarred') {
        starred = action.starred
        starCommands.push(starred)
      } else hidden = action.hidden
      revision++
      await route.fulfill({
        json: {
          protocol: 4,
          binding,
          command_id: envelope.command_id,
          admitted_at: Date.now(),
          executed_at: Date.now(),
          status: 'Committed',
          result_ids: [],
          minimum_viewer_revision: String(revision),
        },
      })
    },
  )
  await withReportResponse(page, reportId, () =>
    page.goto(reportPath(reportId)),
  )
  return {
    actions,
    starCommands,
    get hidden() {
      return hidden
    },
    get revision() {
      return revision
    },
    get starred() {
      return starred
    },
    get active() {
      return active
    },
  }
}

test.describe('touch sharing controls', () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 844 } })
  test('list archiving keeps a shared link available after unstar and reload', async ({
    page,
  }) => {
    const fixture = await openSharingDetail(page)
    await page.getByRole('button', { name: 'Report options' }).tap()
    const unstar = page.getByRole('button', {
      name: 'Unstar report',
      exact: true,
    })
    await withFixtureResponse(
      page,
      (r) =>
        new URL(r.url()).pathname.endsWith('/commands') &&
        r.request().postDataJSON().gameplay?.command.action.type ===
          'SetReportStarred',
      () => unstar.tap(),
    )
    expect(fixture.starCommands).toEqual([false])
    await expect(
      page.getByRole('button', { name: 'Star report', exact: true }),
    ).toBeVisible()
    await page.route('*://*/v1/**/reports', (route) => {
      const query = route.request().postDataJSON()
      if (query.filter?.shared_only) {
        expect(route.request().method()).toBe('POST')
        expect(new URL(route.request().url()).pathname).toBe(
          `/v1/universes/${binding.universe}/reports`,
        )
        expect(query.context.binding).toEqual(binding)
        expect(query.include_hidden).toBe(true)
        expect(query.filter.hidden ?? null).toBeNull()
      }
      const items =
        !query.filter?.unread_only &&
        (query.filter?.shared_only
          ? fixture.active && query.include_hidden
          : !fixture.hidden)
          ? [
              {
                id: reportId,
                kind: 'Espionage',
                observed_at: payload.observed_at,
                read: true,
                hidden: fixture.hidden,
                starred: fixture.starred,
                shared: fixture.active,
                preview,
              },
            ]
          : []
      return route.fulfill({
        json: {
          protocol: 4,
          binding,
          request_id: query.context.request_id,
          viewer_revision: String(fixture.revision),
          sampled_at: Date.now(),
          as_of_ms: Date.now(),
          data: {
            items,
            unread_count: 0,
            has_more: false,
            next_cursor: null,
            as_of_ms: Date.now(),
          },
        },
      })
    })
    await withReportListResponse(page, () =>
      page.getByRole('link', { name: 'Back to reports' }).click(),
    )
    const row = page.getByRole('article').filter({
      has: page.getByRole('link', {
        name: 'Espionage report · Copper Horizon',
        exact: true,
      }),
    })
    await withFixtureResponse(
      page,
      (r) =>
        new URL(r.url()).pathname.endsWith('/commands') &&
        r.request().postDataJSON().gameplay?.command.action.type ===
          'SetReportHidden',
      () =>
        row.getByRole('button', { name: 'Archive report', exact: true }).tap(),
    )
    expect(fixture.hidden).toBe(true)
    await expect(row).toHaveCount(0)
    expect(fixture.active).toBe(true)
    expect(fixture.actions).not.toContain('Revoke')
    await withReportResponse(page, reportId, () =>
      page.goto(reportPath(reportId)),
    )
    await page.getByRole('button', { name: 'Report options' }).tap()
    await expect(
      page.getByRole('button', { name: 'Move to inbox', exact: true }),
    ).toBeEnabled()
    await withFixtureResponse(
      page,
      (r) =>
        new URL(r.url()).pathname.endsWith('/share') &&
        r.request().postDataJSON().action.type === 'Create',
      () =>
        page.getByRole('button', { name: 'Share report', exact: true }).click(),
    )
    await expect(page.getByRole('textbox', { name: 'Share link' })).toHaveValue(
      new RegExp(`/reports/shared/${token}$`),
    )
    await withBootstrapResponse(page, () =>
      page.goto(fixtureRoutePath('Andromeda', 'settings', body.id)),
    )
    await withFixtureResponse(
      page,
      (r) =>
        new URL(r.url()).pathname.endsWith('/reports') &&
        r.request().postDataJSON()?.filter?.shared_only === true,
      () =>
        page.getByRole('link', { name: 'Shared reports', exact: true }).tap(),
    )
    const unshare = page.getByRole('button', {
      name: /^Unshare Espionage report · Copper Horizon \[1:2:3\] · .+/,
    })
    await unshare.tap()
    const confirm = page.getByRole('dialog', { name: 'Unshare this report?' })
    await expect(confirm).toContainText('Copper Horizon [1:2:3]')
    await confirm.getByRole('button', { name: 'Keep sharing' }).tap()
    await expect(unshare).toBeFocused()
    expect(fixture.actions).toEqual(['Create'])
    await unshare.tap()
    await withFixtureResponse(
      page,
      (r) =>
        new URL(r.url()).pathname.endsWith('/share') &&
        r.request().postDataJSON().action.type === 'Revoke',
      () =>
        confirm
          .getByRole('button', { name: 'Unshare report', exact: true })
          .tap(),
    )
    await expect(
      page.getByRole('heading', { name: 'No shared reports' }),
    ).toBeVisible()
    expect(fixture.actions).toEqual(['Create', 'Revoke'])
    expect(fixture.hidden).toBe(true)
  })
})
