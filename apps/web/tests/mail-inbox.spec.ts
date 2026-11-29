import { allianceMembershipFixture } from './fixtures/alliance-membership'
import { expect, test } from './fixtures/test'
import {
  binding,
  fixtureReportContext,
  fixtureReportPath,
  id,
  installGameFixture,
  matchesFixtureContext,
} from './fixtures/game'
import {
  withFixtureResponse,
  withReportListResponse,
  withReportResponse,
  withSocialResponse,
} from './fixtures/responses'
import { smallCombatObservation } from './fixtures/small-combat-observation'

test('a report opened from a searched inbox returns to the same filtered list on the selected planet', async ({
  page,
}) => {
  const alliance = allianceMembershipFixture(binding)
  await installGameFixture(page, {
    allianceHonors: alliance.alliance,
    protocol: 4,
    missions: {
      fleets: [],
      incoming: [],
      score_value_micro: '0',
      fleet_slots: '0',
    },
  })
  const peer = id(81)
  const circular = id(82)
  const detail = alliance.own()
  const applicant = detail.applications![0]
  detail.applications = [
    {
      ...applicant,
      id: id(93),
      player: id(94),
      username: 'Earlier Pilot',
      created_at: applicant.created_at - 1,
    },
    applicant,
  ]
  const application = alliance.applicant
  let applicationRead = false
  await page.route(
    (url) =>
      url.pathname === `/api/v4/universes/${binding.universe}/alliances/query`,
    (route) => {
      if (route.request().method() !== 'POST') return route.fallback()
      const { query, context } = route.request().postDataJSON()
      if (query.type !== 'Mine' || !matchesFixtureContext(context))
        return route.fallback()
      return route.fulfill({
        json: {
          ...context,
          sampled_at: smallCombatObservation.at,
          directory: [],
          directory_count: 0,
          applications: [],
          alliance: detail,
        },
      })
    },
  )
  await page.route(
    (url) =>
      url.pathname === `/api/v4/universes/${binding.universe}/social/commands`,
    (route) => {
      if (route.request().method() !== 'POST') return route.fallback()
      const { context, action, command_id } = route.request().postDataJSON()
      if (
        !matchesFixtureContext(context) ||
        action.type !== 'ReadApplication' ||
        action.application !== application
      )
        return route.fallback()
      applicationRead = true
      return route.fulfill({ json: { command_id, message: null } })
    },
  )
  await page.route(
    (url) =>
      url.pathname === `/api/v4/universes/${binding.universe}/social/query`,
    (route) => {
      if (route.request().method() !== 'POST') return route.fallback()
      const { query, context } = route.request().postDataJSON()
      if (
        !matchesFixtureContext(context) ||
        !['Circulars', 'Conversations'].includes(query.type) ||
        query.cursor
      )
        return route.fallback()
      const sent_at = smallCombatObservation.at + 100
      return route.fulfill({
        json: {
          ...context,
          ...(query.type === 'Circulars' &&
            query.include_application_notices && {
              application_notices: [
                {
                  id: application,
                  username: 'New Pilot',
                  created_at: sent_at + 1,
                  read: applicationRead,
                },
              ],
            }),
          contact: null,
          contacts: [],
          messages: [],
          next_cursor: null,
          conversations:
            query.type === 'Conversations'
              ? [
                  {
                    contact: {
                      player: peer,
                      username: 'Vega',
                      accepted: true,
                      blocked: false,
                      request: null,
                      requested_by: null,
                    },
                    latest: {
                      sender: peer,
                      id: id(83),
                      sequence: '1',
                      body: 'Convoy arrived.',
                      sent_at,
                    },
                    unread: true,
                  },
                ]
              : [],
          circulars:
            query.type === 'Circulars'
              ? [
                  {
                    id: circular,
                    alliance: id(84),
                    alliance_name: 'Deep Space',
                    alliance_tag: 'DS',
                    sender: peer,
                    sender_name: 'Vega',
                    body: 'Escort assignments',
                    sent_at,
                    read: false,
                  },
                ]
              : [],
        },
      })
    },
  )
  const header = {
    id: id(62),
    kind: 'Combat',
    read: true,
    hidden: false,
    observed_at: smallCombatObservation.at,
    preview: {
      kind: 'Combat',
      target_name: 'Nova Roma',
      target: smallCombatObservation.target,
    },
  }
  const other = {
    id: id(63),
    kind: 'SpyContact',
    read: true,
    hidden: false,
    observed_at: smallCombatObservation.at - 1,
  }
  await page.route(
    (url) => url.pathname === fixtureReportPath(),
    (route) => {
      const query = route.request().postDataJSON()
      const context = fixtureReportContext(route)
      const items =
        query.filter?.unread_only || query.filter?.hidden ? [] : [header, other]
      return route.fulfill({
        json: {
          protocol: 4,
          binding,
          request_id: context.request_id,
          viewer_revision: '1',
          as_of_ms: header.observed_at,
          sampled_at: header.observed_at,
          data: {
            items,
            next_cursor: null,
            has_more: false,
            as_of_ms: header.observed_at,
          },
        },
      })
    },
  )
  await page.route(
    (url) => url.pathname === fixtureReportPath(header.id),
    (route) =>
      route.fulfill({
        json: {
          protocol: 4,
          binding,
          request_id: fixtureReportContext(route, header.id).request_id,
          viewer_revision: '1',
          as_of_ms: header.observed_at,
          sampled_at: header.observed_at,
          data: { header, payload: smallCombatObservation },
        },
      }),
  )
  const path = '/u/andromeda/b/' + id(6) + '/messages'
  await withSocialResponse(page, 'Conversations', () =>
    withSocialResponse(page, 'Circulars', () =>
      page.goto('/u/andromeda/b/' + id(6) + '/menu'),
    ),
  )
  const messages = page
    .getByRole('navigation', { name: 'Menu destinations' })
    .getByRole('link', { name: 'Messages — unread items' })
  await expect(messages.getByRole('status')).toHaveAccessibleName(
    '3 unread items',
  )
  await expect(
    page
      .getByRole('complementary', { name: 'Game navigation' })
      .getByRole('link', { name: 'Messages — unread items' }),
  ).toBeVisible()
  await withReportListResponse(page, () => messages.click())
  const inbox = page.getByRole('region', { name: 'Combined inbox' })
  await expect(inbox.getByRole('article')).toHaveCount(5)
  await expect(
    inbox.getByRole('link', { name: 'Open conversation with Vega · Unread' }),
  ).toHaveAttribute('href', path + '?player=' + peer + '&folder=Inbox')
  await expect(
    inbox.getByRole('link', { name: 'Deep Space · Unread' }),
  ).toHaveAttribute('href', path + '?circular=' + circular)
  const search = page.getByRole('searchbox')
  const filters = page.getByRole('group', { name: 'Message type' })
  const types = async (name: string) =>
    filters.getByRole('button', { name, exact: true }).click()
  await search.fill('Vega')
  await types('Conversations')
  await expect(search).toHaveValue('Vega')
  await expect(inbox.getByRole('article')).toHaveCount(1)
  await expect(
    inbox.getByRole('link', { name: /Open conversation with Vega/ }),
  ).toBeVisible()
  await types('Alliance')
  await expect(inbox.getByRole('article')).toHaveCount(1)
  await expect(inbox.getByRole('link', { name: /Deep Space/ })).toBeVisible()
  await types('Reports')
  await expect(inbox.getByRole('article')).toHaveCount(0)
  await expect(
    inbox.getByRole('heading', { name: 'No matching messages' }),
  ).toBeVisible()
  await expect(
    filters.getByRole('button', { name: 'Reports', exact: true }),
  ).toBeFocused()
  await search.fill('Nova Roma')
  await expect(inbox.getByRole('article')).toHaveCount(1)
  await withReportResponse(page, header.id, () =>
    inbox.getByRole('link', { name: /Nova Roma/ }).click(),
  )
  await expect(page).toHaveURL(
    new RegExp(path + '\\?report=' + header.id + '&folder=Reports$'),
  )
  await expect(
    page
      .getByRole('region', { name: 'Report observation' })
      .getByRole('heading', { name: 'Victory', exact: true }),
  ).toBeVisible()
  await page.getByRole('link', { name: 'Back to reports' }).click()
  await expect(page).toHaveURL(new RegExp(path + '\\?folder=Reports$'))
  await expect(
    filters.getByRole('button', { name: 'Reports', exact: true }),
  ).toHaveAttribute('aria-pressed', 'true')
  await expect(search).toHaveValue('Nova Roma')
  await expect(inbox.getByRole('article')).toHaveCount(1)
  await expect(inbox.getByRole('link', { name: /Nova Roma/ })).toBeVisible()
  // Typing in the legacy reader crosses routes and must focus the new inbox input.
  await withReportResponse(page, header.id, () =>
    page.goto('/u/andromeda/b/' + id(6) + '/reports/' + header.id),
  )
  await expect(
    page.getByRole('region', { name: 'Report observation' }),
  ).toBeVisible()
  await search.fill('Vga')
  await expect(page).toHaveURL(new RegExp(path + '$'))
  // Return to the cached reader with a nonempty query. A mid-string edit must
  // survive the input remount with the caret after the inserted character.
  await page.goBack()
  await expect(
    page.getByRole('region', { name: 'Report observation' }),
  ).toBeVisible()
  await expect(search).toHaveValue('Vga')
  await search.focus()
  await search.press('Home')
  await search.press('ArrowRight')
  await page.keyboard.type('e')
  await expect(page).toHaveURL(new RegExp(path + '$'))
  await expect(search).toBeFocused()
  await expect(search).toHaveValue('Vega')
  await expect
    .poll(() =>
      search.evaluate((el: HTMLInputElement) => [
        el.selectionStart,
        el.selectionEnd,
      ]),
    )
    .toEqual([2, 2])
  await expect(
    inbox.getByRole('link', { name: /Open conversation with Vega/ }),
  ).toBeVisible()
  await search.fill('')
  await types('Alliance')
  await expect(inbox.getByRole('article')).toHaveCount(2)
  const notice = inbox.getByRole('link', { name: 'New Pilot · Unread' })
  await withFixtureResponse(
    page,
    (response) =>
      response.url().endsWith('/alliances/query') &&
      response.request().postDataJSON()?.query.type === 'Mine',
    () =>
      withFixtureResponse(
        page,
        (response) =>
          response.url().endsWith('/social/commands') &&
          response.request().postDataJSON()?.action.type ===
            'ReadApplication' &&
          response.request().postDataJSON()?.action.application === application,
        () => notice.click(),
      ),
  )
  await expect(page).toHaveURL(
    '/u/andromeda/b/' + id(6) + '/alliance/applications/' + application,
  )
  await expect(
    page.getByRole('button', { name: 'Accept New Pilot' }),
  ).toBeVisible()
  await expect(
    page.getByRole('button', { name: '2 unread items. Open command HUD' }),
  ).toBeVisible()
})
