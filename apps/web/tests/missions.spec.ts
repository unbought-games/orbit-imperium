import { navigate } from './fixtures/navigation'
import { test, expect } from './fixtures/test'
import { readFileSync } from 'node:fs'
import {
  withFixtureResponse,
  withReportListResponse,
  withReportResponse,
} from './fixtures/responses'

test('paginated inbox remains usable after leaving a pending report detail', async ({
  page,
}) => {
  const accounts = JSON.parse(
    readFileSync(process.env.ORBIT_MVP_ACCOUNTS_FILE!, 'utf8'),
  ) as { name: string; password: string }[]
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto('/login')
  await page.getByLabel('Account', { exact: true }).fill(accounts[0].name)
  await page.getByLabel('Password').fill(accounts[0].password)
  await page.getByRole('button', { name: 'Sign in', exact: true }).click()
  await expect(page.locator('main h1')).toHaveText(/^Empire —/)
  // Use the server's real continuation and real headers; only shrink the first page.
  let first = '',
    cursor = '',
    second = ''
  await page.route(/\/api\/v4\/universes\/[^/]+\/reports$/, async (route) => {
    const query = route.request().postDataJSON()
    if (query.filter?.unread_only !== false || query.filter.hidden)
      return route.fallback()
    const response = await route.fetch({
      postData: { ...query, limit: query.cursor ? 50 : 1 },
    })
    expect(response.ok()).toBe(true)
    const { data } = await response.json()
    if (!query.cursor) {
      first = data.items[0].id
      cursor = data.next_cursor
    } else if (query.cursor === cursor) second = data.items[0].id
    await route.fulfill({ response })
  })
  await withReportListResponse(page, () => navigate(page, 'Messages'))
  expect(cursor).toBeTruthy()
  await page
    .getByRole('group', { name: 'Message type' })
    .getByRole('button', { name: 'Reports', exact: true })
    .click()
  const more = page.getByRole('button', {
    name: 'Load more reports',
    exact: true,
  })
  await more.focus()
  await withFixtureResponse(
    page,
    (r) =>
      r.request().method() === 'POST' &&
      new URL(r.url()).pathname.endsWith('/reports') &&
      r.request().postDataJSON().cursor === cursor,
    () => more.press('Enter'),
  )
  await expect(
    page.locator(`main article a[href*="report=${second}"]`),
  ).toBeVisible()
  await page.getByRole('button', { name: 'Inbox actions' }).click()
  await page.getByRole('menuitem', { name: 'Manage reports' }).click()
  expect(second).toBeTruthy()
  expect(second).not.toBe(first)
  const link = (id: string) =>
    page.locator(`main article a[href$="/reports/${id}"]`)
  await expect(link(second)).toBeVisible()
  let release!: () => void
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  let reached!: () => void
  const requested = new Promise<void>((resolve) => {
    reached = resolve
  })
  await page.route(`**/api/v4/universes/*/reports/${first}`, async (route) => {
    reached()
    await held
    await route.continue()
  })
  try {
    await Promise.all([requested, link(first).click()])
    await page.goBack()
    await expect(link(second)).toBeVisible()
    await withReportResponse(page, second, () => link(second).click())
    await expect(
      page.getByRole('region', { name: 'Report observation' }),
    ).toBeVisible()
  } finally {
    release()
    await page.unrouteAll({ behavior: 'wait' })
  }
})
