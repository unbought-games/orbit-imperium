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
  withReportListResponse,
  withReportResponse,
  withSocialResponse,
} from './fixtures/responses'
import { smallCombatObservation } from './fixtures/small-combat-observation'

test('a report opened from a searched inbox returns to the same filtered list on the selected planet', async ({
  page,
}) => {
  await installGameFixture(page, {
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
  const application = id(85)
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
                  username: 'Vega II',
                  created_at: sent_at + 1,
                  read: false,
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
  await expect(inbox.getByRole('article')).toHaveCount(2)
  await expect(
    inbox.getByRole('link', { name: 'Vega II · Unread' }),
  ).toHaveAttribute(
    'href',
    '/u/andromeda/b/' + id(6) + '/alliance/applications/' + application,
  )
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
  // Report management uses another route. The first keystroke must hand focus and the caret to the inbox.
  await page.getByRole('button', { name: 'Inbox actions' }).click()
  await page.getByRole('menuitem', { name: 'Manage reports' }).click()
  await expect(
    page.getByRole('heading', { name: 'Manage reports' }),
  ).toBeVisible()
  await search.fill('V')
  await expect(page).toHaveURL(new RegExp(path + '$'))
  await expect(search).toBeFocused()
  await search.pressSequentially('ega')
  await expect(search).toHaveValue('Vega')
  await expect(
    inbox.getByRole('link', { name: /Open conversation with Vega/ }),
  ).toBeVisible()
})
