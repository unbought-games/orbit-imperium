import {folderPicker} from '../fixtures/mobile-mail'
import { test, expect } from './fixture'
import { id } from '../../src/test-support/bootstrap'
import type {} from './messages-screen.scenario'
const epoch = new Date('2026-10-31T14:20:00Z')
test('Messages refreshes an open thread on invalidation and recovers a missed wake without losing the draft', async ({
  page,
}) => {
  await page.clock.pauseAt(epoch)
  await page.goto('/?scenario=messages-screen&failure=1')
  await expect(page.locator('html')).toHaveAttribute(
    'data-component-ready',
    'messages-screen',
  )
  await expect(page.getByRole('alert')).toBeVisible()
  await expect(
    page.getByText('Loading messages…', { exact: true }),
  ).toHaveCount(0)
  const retry = page.getByRole('button', {
    name: 'Retry messages',
    exact: true,
  })
  await page.evaluate(() => window.messagesScreen.hold())
  try {
    await retry.click()
    await expect(
      page.getByText('Loading messages…', { exact: true }),
    ).toBeVisible()
  } finally {
    await page.evaluate(() => window.messagesScreen.release())
  }
  const history = page.getByLabel('Message history'),
    composer = page.getByLabel('Message', { exact: true })
  await expect(history.getByText('Message 2', { exact: true })).toBeVisible()
  // Read-position writes are a separate asynchronous phase before polling.
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          window.messagesScreen.commands.filter((c) => c.type === 'Read')
            .length,
      ),
    )
    .toBe(1)
  await page.getByRole('button', { name: 'Reply', exact: true }).click()
  await expect(composer).toBeEnabled()
  const header = page
    .getByRole('searchbox', { name: 'Search inbox' })
    .locator('xpath=ancestor::header')
  const form = composer.locator('xpath=ancestor::form')
  const [headerBox, formBox] = await Promise.all([
    header.boundingBox(),
    form.boundingBox(),
  ])
  expect(formBox!.x).toBeCloseTo(headerBox!.x, 0)
  expect(formBox!.width).toBeCloseTo(headerBox!.width, 0)
  await composer.fill('Keep this draft')
  const counts = () =>
    page.evaluate(() => ({
      history: window.messagesScreen.requests.filter(
        (q) => q.type === 'Messages',
      ).length,
      inbox: window.messagesScreen.requests.filter(
        (q) => q.type === 'Conversations',
      ).length,
    }))
  const lastCursor = () =>
    page.evaluate(
      () =>
        window.messagesScreen.requests
          .filter((q) => q.type === 'Messages')
          .at(-1)?.after,
    )
  const before = await counts()
  await page.evaluate(() => {
    window.messagesScreen.hold()
    window.messagesScreen.fail()
  })
  try {
    await page.clock.fastForward(119_999)
    expect(await counts()).toEqual(before)
    await page.evaluate(() => window.messagesScreen.invalidate())
    await expect
      .poll(counts)
      .toEqual({ history: before.history + 1, inbox: before.inbox })
    expect(await lastCursor()).toBe(id(1002))
    await expect(history.getByText('Message 2', { exact: true })).toBeVisible()
    await expect(
      page.getByText('Loading messages…', { exact: true }),
    ).toHaveCount(0)
  } finally {
    await page.evaluate(() => window.messagesScreen.release())
  }
  await expect(page.getByRole('alert')).toBeVisible()
  await expect(composer).toBeFocused()
  await expect(composer).toHaveValue('Keep this draft')
  await page.evaluate(() => window.messagesScreen.incoming())
  await retry.click()
  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect(history.getByText('Message 3', { exact: true })).toBeVisible()
  await expect(composer).toHaveValue('Keep this draft')
  expect(await lastCursor()).toBe(id(1002))
  // The next delivery has no invalidation. After the prior read has settled,
  // the fallback must fetch only new messages and leave the composer alone.
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          window.messagesScreen.commands.filter((c) => c.type === 'Read')
            .length,
      ),
    )
    .toBe(2)
  const settled = await counts()
  await page.evaluate(() => window.messagesScreen.incoming())
  await page.clock.runFor(1)
  await expect
    .poll(counts)
    .toEqual({ history: settled.history + 1, inbox: settled.inbox })
  await expect(history.getByText('Message 4', { exact: true })).toBeVisible()
  await expect(composer).toHaveValue('Keep this draft')
  expect(await lastCursor()).toBe(id(1003))
})

test('reading the delivered conversation clears its accessible unread action and hiding removes the list row', async ({
  page,
}) => {
  await page.goto('/?scenario=messages-screen&list=1')
  await expect(page.locator('html')).toHaveAttribute(
    'data-component-ready',
    'messages-screen',
  )
  const open = page.getByRole('link', { name: /Open conversation with Nova/ })
  await expect(open).toHaveAccessibleName(
    'Open conversation with Nova · Unread',
  )
  await open.click()
  await expect(
    page.getByLabel('Message history').getByText('Message 2', { exact: true }),
  ).toBeVisible()
  await expect
    .poll(() =>
      page.evaluate(() =>
        window.messagesScreen.commands.filter((c) => c.type === 'Read'),
      ),
    )
    .toEqual([{ type: 'Read', player: id(800), message: id(1002) }])
  await page
    .getByRole('button', { name: 'Back to conversations', exact: true })
    .click()
  await expect(open).toHaveAccessibleName('Open conversation with Nova')
  await expect(open).not.toContainText('Unread')
  await open.click()
  await page
    .getByRole('group', { name: 'Conversation options' })
    .getByRole('button', { name: 'Hide conversation', exact: true })
    .click()
  await expect(page.getByText(/No conversations yet/)).toBeVisible()
  expect(
    await page.evaluate(() =>
      window.messagesScreen.commands.filter((c) => c.type === 'Hide'),
    ),
  ).toHaveLength(1)
})

test('composing an alliance circular delivers it into the filtered inbox and keeps it available after reading', async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/?scenario=messages-screen&list=1')
  await page.getByRole('button', { name: 'Compose', exact: true }).click()
  const modal = page.getByRole('dialog')
  await modal.getByRole('button', { name: 'Circular to [STAR]' }).click()
  await expect(modal.getByText('Starlight', { exact: true })).toBeVisible()
  await modal
    .getByLabel('Alliance announcement')
    .fill('**Meet at the outpost.**')
  await modal
    .getByRole('button', { name: 'Send circular', exact: true })
    .click()
  await expect(modal).toHaveCount(0)
  const inbox = page.getByRole('region', { name: 'Combined inbox' })
  await expect(folderPicker(page)).toHaveAccessibleName('Choose folder, Alliance')
  await inbox.getByRole('link', { name: 'Starlight', exact: true }).click()
  await expect(
    page
      .getByRole('article')
      .locator('strong')
      .filter({ hasText: 'Meet at the outpost.' }),
  ).toBeVisible()
  await expect(page.getByRole('button', { name: /reply all/i })).toHaveCount(0)
  await expect(
    page.getByRole('button', { name: 'Hide circular', exact: true }),
  ).toHaveCount(0)
  await page.getByRole('button', { name: 'Back to alliance messages' }).click()
  await expect(
    inbox.getByRole('link', { name: 'Starlight', exact: true }),
  ).toBeVisible()
})

test('opening an unread circular displays its envelope and typing in its header searches all mail', async ({
  page,
}) => {
  await page.goto('/?scenario=messages-screen&list=1&incoming=1')
  const folders = page.getByRole('group', { name: 'Message type' })
  const search = page.getByRole('searchbox', { name: 'Search inbox' })
  const allianceFilter = folders.getByRole('button', {
    name: 'Alliance',
    exact: true,
  })
  await expect(allianceFilter.getByText('1', { exact: true })).toBeVisible()
  await allianceFilter.click()
  await page.getByRole('link', { name: 'Starlight · Unread' }).click()
  const letter = page.getByRole('article', { name: 'Circular from Nova' })
  await expect(letter).toContainText('Escort assignments for tomorrow.')
  await expect(letter).toContainText('To all members of [STAR]')
  await expect
    .poll(() =>
      page.evaluate(() =>
        window.messagesScreen.commands.filter((a) => a.type === 'ReadCircular'),
      ),
    )
    .toEqual([{ type: 'ReadCircular', circular: id(557) }])
  await expect(allianceFilter.getByText('0', { exact: true })).toBeVisible()
  await expect(allianceFilter).toHaveAccessibleDescription('0 unread')
  await expect(page.getByRole('button', { name: 'Hide circular' })).toHaveCount(
    0,
  )
  await page.getByRole('button', { name: 'Reply privately' }).click()
  await page
    .getByRole('region', { name: 'Conversation', exact: true })
    .getByRole('button', { name: 'Back to alliance messages' })
    .click()
  await expect(
    folders.getByRole('button', { name: 'Alliance' }),
  ).toHaveAttribute('aria-pressed', 'true')
  const circular = page.getByRole('link', { name: 'Starlight', exact: true })
  await expect(circular).toBeVisible()
  await circular.click()
  await search.pressSequentially('Nova')
  await expect(search).toBeFocused()
  await expect(search).toHaveValue('Nova')
  await expect(
    folders.getByRole('button', { name: 'All types' }),
  ).toHaveAttribute('aria-pressed', 'true')
  await expect(
    page.getByRole('link', { name: /Open conversation with Nova/ }),
  ).toBeVisible()
  await expect(
    page.getByRole('link', { name: 'Starlight', exact: true }),
  ).toBeVisible()
  await page.getByRole('link', { name: 'Starlight', exact: true }).click()
  await page.getByRole('button', { name: 'Reply privately' }).click()
  const peerReader = page.getByRole('region', {
    name: 'Conversation',
    exact: true,
  })
  await expect(
    peerReader.getByRole('link', { name: 'Nova profile details', exact: true }),
  ).toHaveAttribute('href', '/profiles/empire/' + id(800))
  await expect(
    peerReader.getByRole('textbox', { name: 'Message', exact: true }),
  ).toBeFocused()
  await peerReader.getByRole('button', { name: 'Back to inbox' }).click()
  await expect(
    folders.getByRole('button', { name: 'All types' }),
  ).toHaveAttribute('aria-pressed', 'true')
  await expect(search).toHaveValue('Nova')
  await expect(
    page.getByRole('link', { name: 'Starlight', exact: true }),
  ).toBeVisible()
})

test('saved message recovery refreshes the mounted thread without losing a newer draft', async ({
  page,
}) => {
  await page.goto('/?scenario=messages-screen&recovery=1')
  await expect(page.locator('html')).toHaveAttribute(
    'data-component-ready',
    'messages-screen',
  )
  const history = page.getByLabel('Message history')
  await expect(history.getByText('Message 2', { exact: true })).toBeVisible()
  await page.getByRole('button', { name: 'Reply', exact: true }).click()
  const draft = page.getByLabel('Message', { exact: true })
  await draft.fill('Keep my newer draft')
  const listReads = () =>
    page.evaluate(
      () =>
        window.messagesScreen.requests.filter(
          (q) => q.type === 'Conversations' && q.limit === 30,
        ).length,
    )
  const beforeRecovery = await listReads()
  await page.evaluate(() => window.messagesScreen.recover())
  await expect(
    history.getByText('Recovered message', { exact: true }),
  ).toBeVisible()
  await expect(draft).toHaveValue('Keep my newer draft')
  expect(await listReads()).toBe(beforeRecovery)
  expect(
    await page.evaluate(() =>
      window.messagesScreen.commands.filter((c) => c.type === 'Send'),
    ),
  ).toHaveLength(2)
})
