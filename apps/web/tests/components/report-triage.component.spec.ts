import {
  mobileInboxAction,
  chooseMobileFolder,
  folderPicker,
} from '../fixtures/mobile-mail'
import { id } from '../../src/test-support/bootstrap'
import { test, expect, type Page } from './fixture'
import { installMixedInbox } from './mixed-inbox-fixture'
import { mountHud } from './mount-hud'
import { body } from '../../src/test-support/empire'

const articles = (page: Page) => page.getByRole('article')
const archiveAll = (page: Page) =>
  page.getByRole('button', { name: 'Archive all', exact: true })
const edit = (page: Page) => page.getByRole('button', { name: 'Edit inbox' })
async function openCleanup(page: Page) {
  if (page.viewportSize()!.width < 768)
    await mobileInboxAction(page, 'Archive all…')
  else await archiveAll(page).click()
  const dialog = page.getByRole('dialog', {
    name: 'Archive inbox items',
    exact: true,
  })
  await expect(dialog).toBeVisible()
  return dialog
}

async function setStatus(page: Page, value: string) {
  const title =
    page.viewportSize()!.width < 768 ? 'Search and filter' : 'Filter reports'
  await page.getByRole('button', { name: title, exact: true }).click()
  const dialog = page.getByRole('dialog', { name: title })
  await dialog.getByRole('combobox', { name: 'Status' }).selectOption(value)
  await dialog.getByRole('button', { name: /Dismiss (sheet|popover)/ }).click()
  await expect(dialog).toBeHidden()
}

for (const width of [390, 1280]) {
  test(`native filter pickers keep their panel in place and return focus at ${width}px`, async ({
    page,
    mount,
  }) => {
    await page.setViewportSize({ width, height: 900 })
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await mount('report-triage')
    const rows = articles(page)
    await expect(rows).toHaveCount(5)
    const mobile = width === 390
    const title = mobile ? 'Search and filter' : 'Filter reports'
    const trigger = page.getByRole('button', { name: title, exact: true })
    const original = await trigger.elementHandle()
    await expect(rows.getByRole('checkbox')).toHaveCount(0)
    const filter = page.getByRole('dialog', { name: title })
    if (mobile) {
      await trigger.click()
      await filter
        .getByRole('combobox', { name: 'Sort by' })
        .selectOption('oldest')
    } else {
      const oldest = page.getByRole('button', {
        name: 'Oldest first',
        exact: true,
      })
      await oldest.click()
      await expect(oldest).toHaveAttribute('aria-pressed', 'true')
      await trigger.click()
    }
    await expect(rows.first()).toContainText('Fleet Returned')
    await expect(rows.first()).toContainText('10 days ago')
    const panel = mobile
      ? filter.getByRole('region', { name: title + ' sheet' })
      : filter
    if (width === 1280)
      await expect(
        filter.getByRole('button', { name: 'Dismiss popover' }),
      ).toBeFocused()
    const initial = await panel.boundingBox()
    for (const name of ['Report type', 'Status']) {
      const select = filter.getByRole('combobox', { name, exact: true })
      await select.focus()
      await expect(select).toBeFocused()
      await page.evaluate(
        () =>
          new Promise<void>((resolve) =>
            requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
          ),
      )
      expect(await panel.boundingBox()).toEqual(initial)
    }
    await filter
      .getByRole('combobox', { name: 'Report type' })
      .selectOption('Espionage')
    await filter
      .getByRole('combobox', { name: 'Status' })
      .selectOption('unread')
    expect(await panel.boundingBox()).toEqual(initial)
    await filter
      .getByRole('button', { name: /Dismiss (sheet|popover)/ })
      .click()
    await expect(filter).toBeHidden()
    await expect(trigger).toBeFocused()
    await expect(rows).toHaveCount(1)
    await expect(rows.first()).toContainText('Espionage')
    if (mobile) {
      await trigger.click()
      await filter.getByRole('combobox', { name: 'Status' }).selectOption('all')
      await expect(rows).toHaveCount(2)
      await filter.getByRole('button', { name: 'Reset' }).click()
      await filter.getByRole('button', { name: 'Show results' }).click()
      await expect(rows).toHaveCount(5)
      await mobileInboxAction(page, 'Select messages')
    } else {
      const chips = page.getByRole('region', { name: 'Combined inbox' })
      await expect(
        chips.getByRole('button', { name: /^Remove .* filter$/ }),
      ).toHaveCount(2)
      await chips.getByRole('button', { name: 'Remove unread filter' }).click()
      await expect(rows).toHaveCount(2)
      await chips
        .getByRole('button', { name: 'Remove Espionage filter' })
        .click()
      await expect(rows).toHaveCount(5)
      await edit(page).click()
    }
    const bar = page.getByRole('group', { name: 'Inbox selection' })
    await expect(rows.getByRole('checkbox')).toHaveCount(5)
    const archive = bar.getByRole('button', { name: 'Archive', exact: true })
    if (mobile) await expect(archive).toHaveCount(0)
    else await expect(archive).toBeDisabled()
    await bar.getByRole('button', { name: 'Select all' }).click()
    await expect(bar).toContainText('5 selected')
    await expect(
      bar.getByRole('button', { name: 'Archive', exact: true }),
    ).toBeEnabled()
    await page.getByRole('button', { name: 'Done editing' }).click()
    await expect(bar).toBeHidden()
    if (!mobile)
      expect(await original!.evaluate((el) => el.isConnected)).toBe(true)
    else await expect(trigger).toBeVisible()
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBeLessThanOrEqual(width)
  })
}

test('changing filters clears selection and rejecting the bulk command restores its rows and checkboxes', async ({
  page,
  mount,
}) => {
  await page.setViewportSize({ width: 1280, height: 900 })
  await mount('report-triage')
  const rows = articles(page)
  await expect(rows).toHaveCount(5)
  await edit(page).click()
  await rows.first().getByRole('checkbox').check()
  await setStatus(page, 'unread')
  await expect(rows).toHaveCount(2)
  const bar = page.getByRole('group', { name: 'Inbox selection' })
  await expect(bar).toContainText('0 selected')
  await expect(
    bar.getByRole('button', { name: 'Archive', exact: true }),
  ).toBeDisabled()
  await rows
    .last()
    .getByRole('checkbox')
    .click({ modifiers: ['Shift'] })
  await expect(bar).toContainText('1 selected')
  await expect(rows.first().getByRole('checkbox')).not.toBeChecked()
  await bar.getByRole('button', { name: 'Select all' }).click()
  await page.evaluate(() => {
    window.reportTriage.port.submit = async (envelope) => {
      await new Promise<void>((resolve) => {
        window.releaseReportPort = resolve
      })
      return {
        protocol: 4,
        binding: envelope.binding,
        command_id: envelope.command_id,
        admitted_at: 1,
        executed_at: 1,
        status: 'Rejected',
        code: 'NotFound',
      }
    }
  })
  try {
    await bar.getByRole('button', { name: 'Archive', exact: true }).click()
    await expect(rows).toHaveCount(0)
    await expect(
      page.getByRole('status').filter({ hasText: 'Updating inbox…' }),
    ).toBeVisible()
  } finally {
    await page.evaluate(() => window.releaseReportPort?.())
  }
  await expect(page.getByTestId('game-error-banner')).toContainText(
    'Action rejected: Not Found',
  )
  await expect(rows).toHaveCount(2)
  await expect(rows.nth(0).getByRole('checkbox')).toBeChecked()
  await expect(rows.nth(1).getByRole('checkbox')).toBeChecked()
  await expect(
    bar.getByRole('button', { name: 'Archive', exact: true }),
  ).toBeEnabled()
})

test('archive review retains the custom age across a breakpoint and archives unstarred reports outside the filter', async ({
  page,
  mount,
}) => {
  await page.setViewportSize({ width: 390, height: 900 })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await mount('report-triage')
  const rows = articles(page)
  await expect(rows).toHaveCount(5)
  await installMixedInbox(page)
  await setStatus(page, 'starred')
  await expect(rows).toHaveCount(1)
  const dialog = await openCleanup(page)
  await expect(dialog).toContainText(
    'Applies to the entire inbox. Starred reports stay.',
  )
  await expect(
    dialog.getByRole('button', { name: 'Archive older (1)', exact: true }),
  ).toBeEnabled()
  await dialog
    .getByRole('combobox', { name: 'Older than' })
    .selectOption('custom')
  const hours = dialog.getByRole('spinbutton', { name: 'Hours' })
  await hours.fill('-1')
  await expect(
    dialog.getByRole('button', { name: 'Archive older (0)', exact: true }),
  ).toBeDisabled()
  const all = dialog.getByRole('button', {
    name: 'Archive all (6)',
    exact: true,
  })
  await expect(all).toBeEnabled()
  await hours.fill('48')
  await expect(
    dialog.getByRole('button', { name: 'Archive older (2)', exact: true }),
  ).toBeEnabled()
  await page.setViewportSize({ width: 1280, height: 900 })
  await expect(
    dialog.getByRole('button', { name: 'Dismiss popover' }),
  ).toBeVisible()
  await expect(hours).toHaveValue('48')
  await page.keyboard.press('Escape')
  await expect(dialog).toBeHidden()
  await expect(archiveAll(page)).toBeFocused()
  expect(
    await page.evaluate(() => window.reportTriage.submissions.length + window.reportTriage.inboxMoveAttempts),
  ).toBe(0)
  await openCleanup(page)
  await dialog
    .getByRole('button', { name: 'Archive older (2)', exact: true })
    .click()
  await expect
    .poll(() =>
      page.evaluate(() =>
        window.reportTriage.headers.filter((r) => r.hidden).map((r) => r.id),
      ),
    )
    .toEqual([id(73), id(75)])
  await expect
    .poll(() =>
      page.evaluate(() => {
        const mailbox = window.reportTriage.model.store.getState().mailbox
        return [
          mailbox?.conversations.map((c) => c.contact.player),
          mailbox?.circulars.map((c) => c.id),
        ]
      }),
    )
    .toEqual([[], [id(203)]])
  await openCleanup(page)
  await dialog
    .getByRole('button', { name: 'Archive all (4)', exact: true })
    .click()
  await expect(dialog).toBeHidden()
  await openCleanup(page)
  await expect(
    dialog.getByRole('button', { name: 'Archive all (0)', exact: true }),
  ).toBeDisabled()
  await expect(rows).toHaveCount(1)
  expect(
    await page.evaluate(() => window.reportTriage.headers.map((r) => r.hidden)),
  ).toEqual([true, true, true, true, false, true])
})

test('archive review waits for the final page and keeps its confirm control usable after refusal', async ({
  page,
  mount,
}) => {
  await mount('report-triage')
  await expect(articles(page)).toHaveCount(5)
  await page.evaluate(() => {
    window.reportPageSize = 2
    const { port } = window.reportTriage
    const reports = port.reports!
    const gate = new Promise<void>((resolve) => {
      window.releaseReportPort = resolve
    })
    port.reports = async (...args) => {
      if (args[1]) await gate
      return reports(...args)
    }
    const submit = port.submit
    port.submit = async (envelope) => {
      port.submit = submit
      return {
        protocol: 4,
        binding: envelope.binding,
        command_id: envelope.command_id,
        admitted_at: 1,
        executed_at: 1,
        status: 'Rejected',
        code: 'NotFound',
      }
    }
  })
  const dialog = await openCleanup(page)
  try {
    await expect(
      dialog.getByRole('button', { name: 'Loading inbox…' }),
    ).toBeDisabled()
    expect(
      await page.evaluate(() => window.reportTriage.submissions.length),
    ).toBe(0)
  } finally {
    await page.evaluate(() => window.releaseReportPort?.())
  }
  const all = dialog.getByRole('button', { name: 'Archive all (4)' })
  await all.click()
  const banner = page.getByTestId('game-error-banner')
  await expect(banner).toContainText('Some items couldn’t be moved')
  await expect(articles(page)).toHaveCount(5)
  await banner.getByRole('button', { name: 'Retry', exact: true }).click()
  await expect(articles(page)).toHaveCount(1)
  await openCleanup(page)
  await expect(
    dialog.getByRole('button', { name: 'Archive all (0)' }),
  ).toBeDisabled()
})

test('folder switch holds focus while archived history loads and bulk restoration empties the folder', async ({
  page,
  mount,
}) => {
  await page.setViewportSize({ width: 390, height: 1000 })
  await mount('report-triage')
  const rows = articles(page)
  await expect(rows).toHaveCount(5)
  const folders = folderPicker(page)
  const originalFolder = await folders.elementHandle()
  const actions = page.getByRole('button', { name: 'Inbox actions' })
  const originalEdit = await actions.elementHandle()
  await page.evaluate(() => {
    const { port } = window.reportTriage
    const reports = port.reports!
    const gate = new Promise<void>((resolve) => {
      window.releaseReportPort = resolve
    })
    port.reports = async (...args) => {
      if (args[3]?.filter.hidden) await gate
      return reports(...args)
    }
  })
  await folders.click()
  const archived = page.getByRole('menuitemradio', {
    name: 'Archived',
    exact: true,
  })
  await archived.focus()
  try {
    await archived.press('Space')
    await expect(page.getByText('Loading your inbox')).toBeVisible()
    await expect(rows).toHaveCount(0)
    await expect(
      page.getByRole('region', { name: 'Your archive is empty', exact: true }),
    ).toHaveCount(0)
    await expect(folders).toBeFocused()
  } finally {
    await page.evaluate(() => window.releaseReportPort?.())
  }
  await expect(rows).toHaveCount(1)
  await expect(rows.first()).toContainText('Archived')
  await expect(folders).toHaveAccessibleName('Choose folder, Archived')
  await expect(folders).toBeFocused()
  expect(await originalFolder!.evaluate((el) => el.isConnected)).toBe(true)
  expect(await originalEdit!.evaluate((el) => el.isConnected)).toBe(true)
  await mobileInboxAction(page, 'Select messages')
  await rows.getByRole('checkbox').check()
  await page.getByRole('button', { name: 'Move to inbox', exact: true }).click()
  const empty = page.getByRole('region', {
    name: 'Your archive is empty',
    exact: true,
  })
  await expect(empty).toContainText(
    'Items you archive appear here. Select items to move them back to your inbox.',
  )
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.getByRole('button', { name: 'Done editing' }).click()
  await chooseMobileFolder(page, 'All types')
  await expect(rows).toHaveCount(6)
  await chooseMobileFolder(page, 'Archived')
  await expect(rows).toHaveCount(0)
  await expect(folders).toHaveAccessibleName('Choose folder, Archived')
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true)
})

test('custom archive age persists after a document reload without submitting cleanup', async ({
  page,
  mount,
}) => {
  await page.setViewportSize({ width: 390, height: 900 })
  await mount('report-triage')
  await expect(articles(page)).toHaveCount(5)
  const review = await openCleanup(page)
  const preset = review.getByRole('combobox', { name: 'Older than' })
  await preset.selectOption('24')
  await page.keyboard.press('Escape')
  await expect(review).toBeHidden()
  await openCleanup(page)
  await expect(preset).toHaveValue('24')
  await preset.selectOption('custom')
  await review.getByRole('spinbutton', { name: 'Hours' }).fill('36.5')
  await page.keyboard.press('Escape')
  await expect(review).toBeHidden()
  expect(
    await page.evaluate(() => window.reportTriage.submissions.length),
  ).toBe(0)
  await mount('report-triage')
  await expect(articles(page)).toHaveCount(5)
  await openCleanup(page)
  await expect(preset).toHaveValue('custom')
  await expect(review.getByRole('spinbutton', { name: 'Hours' })).toHaveValue(
    '36.5',
  )
  expect(
    await page.evaluate(() => window.reportTriage.submissions.length),
  ).toBe(0)
})

test('Mark shown as read reports refusal and submits only the filtered rows of the current folder', async ({
  page,
  mount,
}) => {
  await page.addInitScript(() => {
    window.reportUnreadStarred = true
  })
  await mount('report-triage')
  const rows = articles(page)
  await expect(rows).toHaveCount(5)
  await setStatus(page, 'starred')
  await expect(rows).toHaveCount(1)
  const mark = () =>
    page.getByRole('button', { name: 'Mark shown as read' }).click()
  const indicator = page
    .getByRole('status')
    .filter({ hasText: 'Updating inbox…' })
  const success = page.getByText('Shown reports marked as read.', {
    exact: true,
  })
  await page.evaluate(() => {
    const port = window.reportTriage.port
    const mark = port.markReportsRead!
    port.markReportsRead = async () => {
      port.markReportsRead = async (...args) => {
        await new Promise<void>((resolve) => {
          window.releaseReportPort = resolve
        })
        port.markReportsRead = mark
        return mark(...args)
      }
      throw Error('Read unavailable')
    }
  })
  await mark()
  await expect(page.getByRole('alert')).toContainText(
    'Some items couldn’t be marked as read.',
  )
  await expect(rows).toHaveCount(1)
  try {
    await mark()
    await expect(indicator).toBeVisible()
    await expect(edit(page)).toBeDisabled()
    await expect(rows).toHaveCount(1)
  } finally {
    await page.evaluate(() => window.releaseReportPort?.())
  }
  await expect(rows).toHaveCount(1)
  await expect(edit(page)).toBeEnabled()
  await expect(success).toBeHidden()
  expect(
    await page.evaluate(() =>
      window.reportTriage.headers.map((row) => row.read),
    ),
  ).toEqual([false, false, true, true, true, false])
  await page.getByRole('button', { name: 'Archived', exact: true }).click()
  await expect(rows).toHaveCount(1)
  await expect(rows.first()).toContainText('Archived')
  await mark()
  await expect(rows).toHaveCount(1)
  await expect(edit(page)).toBeEnabled()
  await expect(success).toBeHidden()
  expect(
    await page.evaluate(() =>
      window.reportTriage.headers.map((row) => row.read),
    ),
  ).toEqual([false, false, true, true, true, true])
  expect(await page.evaluate(() => window.reportTriage.readBatches)).toEqual([
    [id(74)],
    [id(75)],
  ])
})

// Stream 06 owns pagination and the observer. This covers only the desktop
// actions formerly observed inside the bulk-read report application journey.
test('desktop HUD report actions fit before the first item and allow keyboard focus', async ({
  page,
  mount,
}) => {
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await mountHud(page, mount, { reports: 1 })
  await expect(page.getByTestId('unread-count')).toHaveText('1')
  await page.getByRole('button', { name: 'Open command HUD' }).click()
  const dialog = page.getByRole('dialog', { name: 'Command uplink' })
  const all = dialog.getByRole('link', { name: 'Open inbox', exact: true })
  await expect(all).toBeInViewport()
  const fleets = dialog.getByRole('button', { name: /^Fleets/ })
  await expect(fleets).toHaveAttribute('aria-expanded', 'false')
  const heading = dialog.getByRole('heading', { name: 'Inbox' })
  expect((await fleets.boundingBox())!.y).toBeLessThan(
    (await heading.boundingBox())!.y,
  )
  const actions = dialog.getByRole('group', {
    name: 'Inbox actions',
  })
  await expect(all).toHaveAttribute(
    'href',
    `/u/andromeda/b/${body.id}/messages`,
  )
  for (const action of await actions.locator('a,button').all()) {
    const bounds = (await action.boundingBox())!
    expect([bounds.width, bounds.height]).toEqual([24, 24])
    await expect(action).toHaveAttribute('data-button-variant', 'ghost')
  }
  await all.focus()
  await expect(all).toBeFocused()
  const first = dialog
    .getByLabel('Intelligence list')
    .getByRole('button')
    .first()
  await expect(first).toBeVisible()
  expect((await all.boundingBox())!.y).toBeLessThan(
    (await first.boundingBox())!.y,
  )
})

test('keyboard Load more appends the next report when the sentinel has no intersection', async ({
  page,
  mount,
}) => {
  await page.addInitScript(() => {
    window.reportPageSize = 1
    // No intersection notification is delivered to this document. Keyboard pagination stays available.
    window.IntersectionObserver = class extends IntersectionObserver {
      override observe() {}
    }
  })
  await mount('report-triage')
  const rows = page.locator('main article')
  await expect(rows).toHaveCount(1)
  const more = page.getByRole('button', {
    name: 'Load more reports',
    exact: true,
  })
  await more.focus()
  await more.press('Enter')
  await expect(rows).toHaveCount(2)
  await expect(
    rows.nth(1).getByRole('link', { name: 'Espionage report', exact: true }),
  ).toBeVisible()
})

test('sorting the mixed inbox brings the best observation from beyond the chronological page ahead of newer mail', async ({
  page,
  mount,
}) => {
  await page.addInitScript(() => {
    window.reportPageSize = 1
    window.IntersectionObserver = class extends IntersectionObserver {
      override observe() {}
    }
  })
  await mount('report-triage')
  await expect(articles(page)).toHaveCount(1)
  await installMixedInbox(page)
  await page.getByRole('button', { name: 'All types', exact: true }).click()
  await expect(articles(page)).toHaveCount(3)
  await page.evaluate(() => {
    const { port, headers } = window.reportTriage
    const original = port.reports!
    port.reports = async (...args) => {
      const response = await original(...args)
      if (!response) return response
      const sort = args[3]?.filter.sort
      // Each query has a different first server page, outside the cached newest page.
      const winner = {
        oldest: headers[4],
        total: {
          ...headers[1],
          preview: {
            kind: 'Espionage' as const,
            resources: {
              visibility: 'Known' as const,
              value: {
                metal: '100000000',
                crystal: '40000000',
                deuterium: '20000000',
              },
            },
          },
        },
        fleet: { ...headers[2], fleet_investment: '450000000' },
        defenses: {
          ...headers[3],
          kind: 'Espionage',
          defense_investment: '850000000',
        },
      }
      if (
        sort === 'oldest' ||
        sort === 'total' ||
        sort === 'fleet' ||
        sort === 'defenses'
      ) {
        const report = winner[sort]
        response.data = {
          ...response.data,
          items: [report],
          has_more: true,
          next_cursor: report.id,
        }
      }
      return response
    }
  })
  for (const [criterion, report] of [
    ['Oldest first', id(74)],
    ['Most resources', id(71)],
    ['Fleet score', id(72)],
    ['Defense score', id(73)],
  ] as const) {
    const sort = page
      .getByRole('group', { name: 'Sort inbox' })
      .getByRole('button', { name: criterion, exact: true })
    await sort.click()
    await expect(sort).toHaveAttribute('aria-pressed', 'true')
    await expect(
      articles(page).first().getByRole('link').first(),
    ).toHaveAttribute('href', new RegExp('report=' + report))
    await expect(
      page.getByRole('link', { name: /Open conversation with Vega/ }),
    ).toBeVisible()
    await expect(
      page.getByRole('link', { name: 'Deep Space · Unread', exact: true }),
    ).toBeVisible()
  }
  const newest = page
    .getByRole('group', { name: 'Sort inbox' })
    .getByRole('button', { name: 'Newest first' })
  await newest.click()
  await expect(newest).toHaveAttribute('aria-pressed', 'true')
  await expect(articles(page)).toHaveCount(3)
  await expect(
    articles(page)
      .nth(0)
      .getByRole('link', { name: 'Deep Space · Unread', exact: true }),
  ).toBeVisible()
  await expect(articles(page).nth(1).getByRole('link')).toHaveAttribute(
    'href',
    new RegExp('report=' + id(70)),
  )
  await expect(
    articles(page)
      .nth(2)
      .getByRole('link', { name: /Open conversation with Vega/ }),
  ).toBeVisible()
})
