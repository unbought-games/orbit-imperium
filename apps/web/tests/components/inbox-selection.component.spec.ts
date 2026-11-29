import { expect, test } from './fixture'
import { installMixedInbox } from './mixed-inbox-fixture'
import type {} from './report-triage.scenario'

test('editing a mixed inbox archives and restores selected mail while a starred report stays in place', async ({
  page,
  mount,
}) => {
  await page.addInitScript(() => {
    window.IntersectionObserver = class extends IntersectionObserver {
      override observe() {}
    }
    window.reportPageSize = 2
  })
  await mount('report-triage')
  await expect(page.getByRole('article')).toHaveCount(2)
  await installMixedInbox(page)
  const folder = (name: string) =>
    page
      .getByRole('group', { name: 'Message type' })
      .getByRole('button', { name, exact: true })
  await folder('All types').click()
  const list = page.getByRole('region', { name: 'Combined inbox' })
  await expect(
    list.getByRole('link', { name: /Open conversation with Vega/ }),
  ).toBeVisible()
  await page.getByRole('button', { name: 'Edit inbox' }).click()
  const bar = list.getByRole('group', { name: 'Inbox selection' })
  await list.getByRole('checkbox', { name: /^Select Vega/ }).check()
  await list.getByRole('checkbox', { name: /^Select Returned report/ }).check()
  await expect(bar).toContainText('2 selected')
  await bar.getByRole('button', { name: 'Mark as read' }).click()
  await expect(bar).toContainText('0 selected')
  await page.getByRole('button', { name: 'Done editing' }).click()
  await expect(
    list.getByRole('link', {
      name: 'Open conversation with Vega',
      exact: true,
    }),
  ).toBeVisible()
  await expect(
    list.getByRole('link', { name: 'Returned report', exact: true }),
  ).toBeVisible()
  await expect(
    list.getByRole('link', { name: 'Deep Space · Unread', exact: true }),
  ).toBeVisible()
  await page.getByRole('button', { name: 'Edit inbox' }).click()
  await expect(list.getByRole('article')).toHaveCount(4)
  await bar.getByRole('button', { name: 'Select all' }).click()
  await expect(bar).toContainText('7 selected')
  await bar.getByRole('button', { name: 'Archive', exact: true }).click()
  await expect(list.getByRole('article')).toHaveCount(1)
  await expect(bar).toContainText('0 selected')
  await folder('Archived').click()
  await expect(
    list.getByRole('checkbox', { name: /^Select Deep Space/ }),
  ).toBeVisible()
  await list.getByRole('checkbox', { name: /^Select Vega/ }).check()
  await list.getByRole('checkbox', { name: /^Select Deep Space/ }).check()
  await bar.getByRole('button', { name: 'Move to inbox' }).click()
  await expect(
    list.getByRole('checkbox', { name: /^Select Deep Space/ }),
  ).toHaveCount(0)
  await folder('All types').click()
  await expect(list.getByRole('article')).toHaveCount(3)
  await expect(
    list.getByRole('checkbox', { name: /^Select Vega/ }),
  ).toBeVisible()
  await expect(
    list.getByRole('checkbox', { name: /^Select Deep Space/ }),
  ).toBeVisible()
})
