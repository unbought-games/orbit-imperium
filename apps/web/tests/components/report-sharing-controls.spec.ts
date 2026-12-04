import { expect, test } from './fixture'
import { id } from '../../src/test-support/bootstrap'
import { withFixtureResponse } from '../fixtures/responses'

test('copy fallback selects the complete public URL and Escape returns focus to Share', async ({
  page,
  mount,
}) => {
  const path = `/v1/universes/${id(3)}/reports/${id(70)}/share`
  await page.route('**' + path, (route) => {
    expect(route.request().postDataJSON().action).toEqual({ type: 'Create' })
    return route.fulfill({
      json: {
        token: id(75),
        options: { include_identity: false, include_coordinates: false },
        viewer_revision: '1',
        header: {
          id: id(70),
          kind: 'Espionage',
          observed_at: 1000,
          read: true,
          hidden: false,
          starred: true,
          shared: true,
        },
      },
    })
  })
  await mount('report-sharing-controls')
  await page.evaluate(() => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: {
        writeText: () =>
          Promise.reject(new DOMException('Denied', 'NotAllowedError')),
      },
    })
    document.execCommand = () => false
  })
  const trigger = page.getByRole('button', { name: 'Share report' })
  await trigger.focus()
  await withFixtureResponse(
    page,
    (res) => new URL(res.url()).pathname === path,
    () => page.keyboard.press('Enter'),
  )
  const dialog = page.getByRole('dialog', { name: 'Share report' })
  const link = dialog.getByRole('textbox', { name: 'Share link' })
  await expect(link).toHaveValue(new RegExp('/reports/shared/' + id(75) + '$'))
  await expect(dialog.getByRole('status')).toContainText(
    'Automatic copying is unavailable.',
  )
  await expect(link).toBeFocused()
  expect(
    await link.evaluate((input: HTMLInputElement) => [
      input.selectionStart,
      input.selectionEnd,
    ]),
  ).toEqual([0, (await link.inputValue()).length])
  await page.evaluate(() => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: undefined,
    })
    document.execCommand = (name) => name === 'copy'
  })
  await dialog.getByRole('button', { name: 'Copy link' }).click()
  await expect(dialog.getByRole('status')).toContainText('Link copied.')
  for (const width of [390, 1440]) {
    await page.setViewportSize({ width, height: 1000 })
    const bounds = (await dialog.boundingBox())!
    expect(bounds.x).toBeGreaterThanOrEqual(0)
    expect(bounds.x + bounds.width).toBeLessThanOrEqual(width)
    expect(
      await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth),
    ).toBe(true)
  }
  await page.keyboard.press('Escape')
  await expect(dialog).toHaveCount(0)
  await expect(trigger).toBeFocused()
})

test('one Share gesture copies the public URL without starring the report', async ({
  page,
  context,
}) => {
  const path = `/v1/universes/${id(3)}/reports/${id(70)}/share`
  const actions: unknown[] = []
  let release!: () => void
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  await page.route('**' + path, async (route) => {
    const request = route.request()
    expect(request.method()).toBe('POST')
    expect(request.headers()['x-csrf-token']).toBe('csrf')
    const { context, action } = request.postDataJSON()
    expect(context.binding).toEqual({
      account: id(1),
      player: id(2),
      universe: id(3),
      epoch: id(4),
    })
    expect(action).toEqual({ type: 'Create' })
    actions.push(action)
    await held
    return route.fulfill({
      json: {
        token: id(75),
        options: { include_identity: true, include_coordinates: true },
        viewer_revision: '2',
        header: {
          id: id(70),
          kind: 'Espionage',
          observed_at: 1000,
          read: true,
          hidden: false,
          starred: false,
          shared: true,
        },
      },
    })
  })
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await page.goto('/?scenario=report-sharing-controls&unpublished')
  await expect(page.locator('html')).toHaveAttribute(
    'data-component-ready',
    'report-sharing-controls',
  )
  const writes = await page.evaluateHandle(() => {
    const writes: {
      activation: boolean
      types: string[]
      state: 'pending' | 'fulfilled' | 'rejected'
    }[] = []
    const write = navigator.clipboard.write.bind(navigator.clipboard)
    navigator.clipboard.write = (items) => {
      const attempt = {
        activation: navigator.userActivation.isActive,
        types: items.flatMap((item) => item.types),
        state: 'pending' as const,
      }
      writes.push(attempt)
      const result = write(items)
      const record = writes[writes.length - 1]
      void result.then(
        () => {
          record.state = 'fulfilled'
        },
        () => {
          record.state = 'rejected'
        },
      )
      return result
    }
    return writes
  })
  try {
    await withFixtureResponse(
      page,
      (r) => new URL(r.url()).pathname === path,
      async () => {
        await page.getByRole('button', { name: 'Share report' }).click()
        // The OS write must begin while the gesture is active, before the
        // publication response can possibly contain a URL.
        expect(await writes.jsonValue()).toEqual([
          { activation: true, types: ['text/plain'], state: 'pending' },
        ])
        release()
      },
    )
    const url = new URL(`/reports/shared/${id(75)}`, page.url()).href
    await expect(page.getByRole('textbox', { name: 'Share link' })).toHaveValue(
      url,
    )
    await expect(page.getByRole('status')).toHaveText('Link copied.')
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(url)
    expect(await writes.jsonValue()).toEqual([
      { activation: true, types: ['text/plain'], state: 'fulfilled' },
    ])
  } finally {
    release()
    await writes.dispose()
  }
  expect(actions).toEqual([{ type: 'Create' }])
  expect(await page.evaluate(() => window.sharingStarCommands)).toEqual([])
  await page.keyboard.press('Escape')
  await expect(
    page.getByRole('button', { name: 'Star report', exact: true }),
  ).toHaveAttribute('aria-pressed', 'false')
})
