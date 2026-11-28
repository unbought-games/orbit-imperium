import { diagnosticScreenshot } from '../fixtures/diagnostic-screenshot'
import { test, expect, type Page } from './fixture'
import type {} from './social.story'
async function open(page: Page) {
  await page
    .getByRole('button', { name: /Open conversation with Nova/ })
    .click()
  await expect(
    page.getByLabel('Message history').getByText('Message 65', { exact: true }),
  ).toBeVisible()
}
async function category(page: Page, name: string) {
  if (['Friends', 'Requests', 'Blocks'].includes(name)) {
    await page.getByRole('button', { name: 'Contacts', exact: true }).click()
    await page.getByRole('menuitemradio', { name, exact: true }).click()
  } else await page.getByRole('button', { name, exact: true }).click()
}
for (const width of [1440, 390]) {
  test.describe(`social components ${width}px`, () => {
    test.use({ viewport: { width, height: 900 } })
    test('conversation shows each sender in chronological order and prepends older correspondence without losing the reply draft', async ({
      page,
      mount,
    }) => {
      // The page must already scroll for an exact reading position to be reachable after a prepend.
      await page.setViewportSize({ width, height: 680 })
      await mount('social-workspace')
      await open(page)
      const history = page.getByLabel('Message history')
      const letters = history.getByRole('article')
      await expect(letters).toHaveCount(3)
      const fold = history.getByRole('button', {
        name: 'Show 47 earlier messages',
      })
      await expect(fold).toHaveText('47', { useInnerText: true })
      await expect(fold).toHaveAttribute('aria-expanded', 'false')
      await expect(letters.first().getByRole('button')).toHaveAttribute(
        'aria-expanded',
        'false',
      )
      await expect(letters.first()).toHaveAccessibleName(
        'Message from you to Nova',
      )
      await expect(
        letters.first().getByText('You', { exact: true }),
      ).toBeVisible()
      await expect(letters.first()).toContainText('Message 16')
      await expect(letters.last()).toHaveAccessibleName(
        'Message from Nova to you',
      )
      await expect(
        letters.last().getByText('Nova', { exact: true }),
      ).toBeVisible()
      await expect(letters.last().getByRole('button')).toHaveAttribute(
        'aria-expanded',
        'true',
      )
      await expect(letters.last().locator('p')).toHaveText('Message 65')
      await expect(
        history.getByText('Message 64', { exact: true }),
      ).toBeVisible()
      const visibleMessages = letters.getByText(/^Message \d+$/)
      const previous = letters.filter({ hasText: 'Message 64' })
      await letters.first().getByRole('button').focus()
      await page.keyboard.press('Tab')
      await expect(fold).toBeFocused()
      await expect(fold.getByText('47', { exact: true })).toBeHidden()
      await expect(fold.locator('svg')).toBeVisible()
      await page.keyboard.press('Tab')
      await expect(previous.getByRole('button')).toBeFocused()
      await page.keyboard.press('Enter')
      await expect(previous.locator('p')).toHaveText('Message 64')
      await page.getByRole('button', { name: 'Reply', exact: true }).click()
      const composer = page.getByLabel('Message', { exact: true })
      await composer.fill('An unfinished message')
      await composer.evaluate((el: HTMLTextAreaElement) =>
        el.setSelectionRange(3, 8),
      )
      const letterTop = () =>
        previous.evaluate((el) => el.getBoundingClientRect().top)
      await previous.evaluate((el) =>
        el.scrollIntoView({ block: 'center', behavior: 'instant' }),
      )
      const beforeArrival = await letterTop()
      await page.evaluate(() => {
        window.socialScenario.incoming()
        return window.socialScenario.poll()
      })
      await expect(
        history.getByText('Message 66', { exact: true }),
      ).toBeVisible()
      await expect(previous.locator('p')).toHaveText('Message 64')
      await expect(
        letters.filter({ hasText: 'Message 65' }).getByRole('button'),
      ).toHaveAttribute('aria-expanded', 'false')
      await expect(letters.last().locator('p')).toHaveText('Message 66')
      await expect(visibleMessages).toHaveText([
        'Message 16',
        'Message 64',
        'Message 65',
        'Message 66',
      ])
      expect(Math.abs((await letterTop()) - beforeArrival)).toBeLessThan(1)
      await expect(composer).toBeFocused()
      await expect(composer).toHaveValue('An unfinished message')
      expect(
        await composer.evaluate((el: HTMLTextAreaElement) => [
          el.selectionStart,
          el.selectionEnd,
        ]),
      ).toEqual([3, 8])
      const older = history.getByRole('button', { name: 'Load older messages' })
      await page.evaluate(() => {
        window.socialScenario.hold()
        void window.socialScenario.poll()
      })
      let anchored: number
      try {
        await expect
          .poll(() =>
            page.evaluate(
              () =>
                window.socialScenario.controller.store.getState()
                  .historyRequest,
            ),
          )
          .toBe('newer')
        await expect(older).toBeEnabled()
        await older.click()
        await expect(older).toBeDisabled()
        await expect(composer).toBeEditable()
        await composer.fill('Edited while older mail is queued')
        await previous.scrollIntoViewIfNeeded()
        await expect(previous).toBeInViewport()
        anchored = await letterTop()
      } finally {
        await page.evaluate(() => window.socialScenario.release())
      }
      await expect(letters.first()).toContainText('Message 1')
      await expect(older).toHaveCount(0)
      await expect(composer).toBeFocused()
      await expect(composer).toHaveValue('Edited while older mail is queued')
      await expect
        .poll(async () => Math.abs((await letterTop()) - anchored))
        .toBeLessThan(1)
      await expect(fold).toHaveAttribute('aria-expanded', 'false')
      await expect(previous.getByRole('button')).toHaveAttribute(
        'aria-expanded',
        'true',
      )
      await expect(previous.locator('p')).toBeVisible()
      await expect(visibleMessages).toHaveText([
        ...Array.from({ length: 16 }, (_, i) => `Message ${i + 1}`),
        'Message 64',
        'Message 65',
        'Message 66',
      ])
      const divider = fold.locator('..')
      const bounds = await divider.boundingBox()
      await divider.click({
        position: { x: bounds!.width - 4, y: bounds!.height / 2 },
      })
      await expect(fold).toBeVisible()
      await fold.press('Enter')
      await expect(
        history.getByRole('button', { name: /earlier messages/i }),
      ).toHaveCount(0)
      await expect(
        history.getByText('Earlier messages', { exact: true }),
      ).toHaveCount(0)
      await expect(
        letters.filter({ hasText: 'Message 17' }).getByRole('button'),
      ).toBeFocused()
      await expect(visibleMessages).toHaveText(
        Array.from({ length: 66 }, (_, i) => `Message ${i + 1}`),
      )
    })
    test('mail reader preserves drafts, keyboard submission and options focus', async ({
      page,
      mount,
    }, info) => {
      await mount('social-workspace')
      await open(page)
      const history = page.getByLabel('Message history')
      await page.getByRole('button', { name: 'Reply', exact: true }).click()
      const composer = page.getByLabel('Message', { exact: true })
      await composer.fill('See you there!')
      await page
        .getByRole('button', { name: 'Back to conversations', exact: true })
        .click()
      await open(page)
      await expect(composer).toHaveValue('See you there!')
      await composer.press('End')
      await composer.press('Enter')
      await expect(composer).toHaveValue('See you there!\n')
      expect(
        await page.evaluate(
          () =>
            window.socialScenario.commands.filter(
              (c) => c.action.type === 'Send',
            ).length,
        ),
      ).toBe(0)
      await composer.press('Control+Enter')
      await expect(
        history.getByText('See you there!', { exact: true }),
      ).toBeVisible()
      await expect(composer).toHaveCount(0)
      await page.getByRole('button', { name: 'Reply', exact: true }).click()
      await composer.fill('🚀'.repeat(4001))
      await expect(
        page.getByRole('button', { name: 'Send message' }),
      ).toBeDisabled()
      await composer.press('Control+Enter')
      expect(
        await page.evaluate(
          () =>
            window.socialScenario.commands.filter(
              (c) => c.action.type === 'Send',
            ).length,
        ),
      ).toBe(1)
      await composer.fill('')
      const options = page.getByRole('button', {
          name: 'Conversation options',
          exact: true,
        }),
        menu = page.getByRole('menu', {
          name: 'Conversation options',
          exact: true,
        })
      if (width >= 1024) {
        const actions = page.getByRole('group', {
          name: 'Conversation options',
        })
        await expect(options).toHaveCount(0)
        const add = actions.getByRole('button', {
          name: 'Add friend',
          exact: true,
        })
        await expect(add).toHaveAttribute('title', 'Add friend')
        await add.focus()
        await page.keyboard.press('Tab')
        await expect(
          actions.getByRole('button', { name: 'Block player' }),
        ).toBeFocused()
      } else {
        await options.click()
        await expect
          .poll(() =>
            menu.evaluate((el) => el.contains(document.activeElement)),
          )
          .toBe(true)
        await page.keyboard.press('Escape')
        await expect(menu).toBeHidden()
        await expect(options).toBeFocused()
      }
      expect(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= innerWidth,
        ),
      ).toBe(true)
      await diagnosticScreenshot(page, {
        path: info.outputPath(`chat-${width}x900.png`),
      })
    })
    test('empty history, failed refresh, long Markdown and blocking preserve usable controls', async ({
      page,
      mount,
    }) => {
      await mount('social-workspace')
      await page.evaluate(() => {
        window.socialScenario.empty()
        window.socialScenario.failHistory()
      })
      await page
        .getByRole('button', { name: /Open conversation with Nova/ })
        .click()
      await expect(page.getByRole('alert')).toHaveText(
        'Messages couldn’t be updated. Try again.',
      )
      await page.getByRole('button', { name: 'Retry messages' }).click()
      await expect(page.getByText('Start your conversation.')).toBeVisible()
      const composer = page.getByLabel('Message', { exact: true })
      await composer.fill('First draft')
      const composerBounds = await composer.boundingBox()
      await page.evaluate(() => {
        window.socialScenario.hold()
        void window.socialScenario.poll()
      })
      await expect(page.getByText('Loading messages…')).toHaveCount(0)
      await expect(composer).toBeFocused()
      expect(await composer.boundingBox()).toEqual(composerBounds)
      await page.evaluate(() => window.socialScenario.release())
      await expect
        .poll(() =>
          page.evaluate(
            () =>
              window.socialScenario.controller.store.getState().historyRequest,
          ),
        )
        .toBeNull()
      await page.evaluate(async () => {
        window.socialScenario.incoming()
        await window.socialScenario.poll()
      })
      await expect(
        page
          .getByLabel('Message history')
          .getByText('Message 1', { exact: true }),
      ).toBeVisible()
      await page.evaluate(async () => {
        window.socialScenario.failHistory()
        await window.socialScenario.poll()
      })
      await expect(page.getByRole('alert')).toHaveText(
        'Messages couldn’t be updated. Try again.',
      )
      await expect(composer).toBeFocused()
      await expect(composer).toHaveValue('First draft')
      await page.getByRole('button', { name: 'Retry messages' }).click()
      await expect(page.getByRole('alert')).toHaveCount(0)
      const long =
        '**Meet** ' +
        'outer-colony-'.repeat(35) +
        '\n\n<script>window.evil=true</script>\n\n![blocked](https://example.com/no.png)'
      await composer.fill(long)
      await page.getByRole('button', { name: 'Send message' }).click()
      const history = page.getByLabel('Message history')
      await expect(
        history.locator('strong').filter({ hasText: 'Meet' }),
      ).toBeVisible()
      await expect(history.locator('img, script')).toHaveCount(0)
      expect(
        await history.evaluate((el) => el.scrollWidth <= el.clientWidth),
      ).toBe(true)
      async function action(name: string) {
        if (width >= 1024)
          return page
            .getByRole('group', { name: 'Conversation options' })
            .getByRole('button', { name, exact: true })
        await page
          .getByRole('button', { name: 'Conversation options', exact: true })
          .click()
        return page.getByRole('menuitem', { name, exact: true })
      }
      await (await action('Block player')).click()
      await expect(
        page.getByText(
          'This player is blocked. Unblock them to send messages.',
        ),
      ).toBeVisible()
      await expect(composer).toHaveCount(0)
      await (await action('Unblock player')).click()
      await page.getByRole('button', { name: 'Reply', exact: true }).click()
      await expect(composer).toBeEnabled()
      await (await action('Add friend')).click()
      await expect(await action('Cancel request')).toBeVisible()
      if (width < 1024) await page.keyboard.press('Escape')
    })
  })
}

test('uncertain submission locks edits and retries the original body before clearing its draft', async ({
  page,
  mount,
}) => {
  await mount('social-workspace')
  await open(page)
  const composer = page.getByLabel('Message', { exact: true })
  await page.getByRole('button', { name: 'Reply', exact: true }).click()
  await composer.fill('Original message')
  await page.evaluate(() => window.socialScenario.failSend())
  await page.getByRole('button', { name: 'Send message' }).click()
  await expect(composer).toBeDisabled()
  await expect(composer).toHaveValue('Original message')
  await page.getByRole('button', { name: 'Retry pending action' }).click()
  await expect(
    page.getByLabel('Message history').getByText('Original message'),
  ).toBeVisible()
  await expect(composer).toHaveCount(0)
  await page.getByRole('button', { name: 'Reply', exact: true }).click()
  await expect(composer).toHaveValue('')
  const commands = await page.evaluate(() =>
    window.socialScenario.commands.filter((c) => c.action.type === 'Send'),
  )
  expect(commands).toHaveLength(2)
  expect(commands[1]).toEqual(commands[0])
})

test('contact menus accept, block, and open a private conversation', async ({
  page,
  mount,
}) => {
  await page.setViewportSize({ width: 390, height: 900 })
  await mount('social-workspace')
  await page.evaluate(() => window.socialScenario.invite())
  await category(page, 'Requests')
  await page.getByRole('button', { name: 'Contact options for Nova' }).click()
  await page
    .getByRole('menuitem', { name: 'Accept friend', exact: true })
    .click()
  await category(page, 'Friends')
  await expect(page.getByText('Nova', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: 'Message Nova', exact: true }).click()
  await expect(page.getByLabel('Message history')).toBeVisible()
  await page
    .getByRole('button', { name: 'Back to conversations', exact: true })
    .click()
  await category(page, 'Friends')
  await page.getByRole('button', { name: 'Contact options for Nova' }).click()
  await expect(
    page.getByRole('menuitem', { name: 'Remove friend' }),
  ).toBeVisible()
  await page
    .getByRole('menuitem', { name: 'Block player', exact: true })
    .click()
  await category(page, 'Blocks')
  await page.getByRole('button', { name: 'Contact options for Nova' }).click()
  await expect(
    page.getByRole('menuitem', { name: 'Unblock player' }),
  ).toBeVisible()
  await page.keyboard.press('Escape')
})
