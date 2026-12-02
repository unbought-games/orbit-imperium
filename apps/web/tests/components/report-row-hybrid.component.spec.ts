import { id } from '../../src/test-support/bootstrap'
import { expect, test } from './fixture'

// Chromium with a primary mouse and a secondary touchscreen.
test.use({
  launchOptions: {
    args: [
      '--blink-settings=availablePointerTypes=6,primaryPointerType=4,availableHoverTypes=2,primaryHoverType=2',
    ],
  },
  viewport: { width: 1280, height: 800 },
})

test('a hybrid desktop separates tapping Archive from opening a report at its timestamp', async ({
  page,
  mount,
}) => {
  await mount('report-triage')
  await page.getByRole('button', { name: 'All types', exact: true }).click()
  const row = (number: number) =>
    page.getByRole('article').filter({
      has: page.locator('a[href*="report=' + id(number) + '"]'),
    })
  expect(
    await page.evaluate(
      () => matchMedia('(hover: hover) and (any-pointer: coarse)').matches,
    ),
  ).toBe(true)
  // Playwright's hasTouch preset would remove the primary mouse.
  const touch = await page.context().newCDPSession(page)
  async function tap(x: number, y: number) {
    await touch.send('Input.dispatchTouchEvent', {
      type: 'touchStart',
      touchPoints: [{ x, y }],
    })
    await touch.send('Input.dispatchTouchEvent', {
      type: 'touchEnd',
      touchPoints: [],
    })
  }
  try {
    const archive = row(72).getByRole('button', { name: 'Archive report' })
    await expect(archive).toBeEnabled()
    expect(
      await archive.evaluate((button) =>
        button.checkVisibility({ opacityProperty: true }),
      ),
    ).toBe(true)
    const action = (await archive.boundingBox())!
    expect(action.width).toBeGreaterThanOrEqual(44)
    expect(action.height).toBeGreaterThanOrEqual(44)
    await tap(action.x + action.width / 2, action.y + action.height - 3)
    await expect(row(72)).toHaveCount(0)

    const time = row(71).locator('time')
    await expect(time).toBeVisible()
    const bounds = (await time.boundingBox())!
    // Tap the outer end, where the Archive button used to cover the time.
    await tap(bounds.x + bounds.width - 5, bounds.y + bounds.height / 2)
    await expect(
      page.getByRole('region', { name: 'Report observation' }),
    ).toBeVisible()
  } finally {
    await touch.detach()
  }
})
