import {
  installAuthorFixture,
  authorCursor,
  earlierArticle,
  formerAuthor,
  namesakeId,
} from './fixtures/newspaper-authors'
import {
  installPressNotices,
  noticeId,
  interviewQuestion,
  interviewId,
  pressReply,
} from './fixtures/press-notices'
import { installEmptyMessageMembership } from './fixtures/message-membership'
import { expect, test } from './fixtures/test'
import { binding, body, id, installGameFixture } from './fixtures/game'
import {
  withBootstrapResponse,
  withFixtureResponse,
} from './fixtures/responses'
import {
  installPressFixture,
  installPrintedCopy,
  pressApi,
  pressEdition,
  pressStory,
  pressIssue,
  veraId,
  printedCorrection,
} from './fixtures/newspaper'

test('a reader shares the lead clipping with someone outside the game', async ({
  page,
  browser,
}) => {
  await page.setViewportSize({ width: 2200, height: 1000 })
  const selectedMoon = id(6)
  await installGameFixture(page, { protocol: 4 })
  await installPressFixture(page)
  const get = (path: string) => (r: import('@playwright/test').Response) =>
    r.request().method() === 'GET' && new URL(r.url()).pathname === path
  await withFixtureResponse(page, get(pressApi + '/editions'), () =>
    withBootstrapResponse(page, () =>
      page.goto('/u/andromeda/b/' + selectedMoon + '/overview'),
    ),
  )
  await withFixtureResponse(
    page,
    get(pressApi + '/editions/' + pressEdition.id),
    () =>
      page
        .getByRole('link', { name: new RegExp(pressEdition.headline) })
        .click(),
  )
  const sections = page.getByRole('navigation', { name: 'Newspaper sections' })
  await expect(sections).toBeVisible()
  const edges = await sections.evaluate((paper) => {
    const rail = document.querySelector('aside[aria-label="Game navigation"]')!
    const sidebar = rail.getBoundingClientRect()
    const bounds = paper.getBoundingClientRect()
    return {
      left: bounds.left,
      right: bounds.right,
      sidebarEnd: sidebar.right,
      outsideMargin: sidebar.left,
      viewport: document.documentElement.clientWidth,
    }
  })
  expect(edges.outsideMargin).toBeGreaterThan(0)
  expect(edges.left).toBeCloseTo(edges.sidebarEnd, 0)
  expect(edges.viewport - edges.right).toBeCloseTo(edges.outsideMargin, 0)
  await expect(
    page.getByRole('group', { name: 'Planet and resources' }),
  ).toHaveCount(0)
  await page
    .getByRole('button', { name: /Threat detected.*Open command HUD/ })
    .click()
  const hud = page.getByRole('dialog', { name: 'Command uplink' })
  await expect(hud).toBeVisible()
  await hud.getByRole('button', { name: 'Close command HUD' }).click()

  const originalPath = pressApi + '/clippings/' + pressStory.id
  await withFixtureResponse(page, get(originalPath + '/corrections'), () =>
    withFixtureResponse(page, get(originalPath), () =>
      page
        .getByRole('link', { name: pressEdition.headline, exact: true })
        .click(),
    ),
  )
  const inGameCorrection = page.getByRole('link', {
    name: printedCorrection.headline,
    exact: true,
  })
  await expect(inGameCorrection).toBeVisible()
  const target = new URL(
    (await inGameCorrection.getAttribute('href'))!,
    page.url(),
  )
  expect(target.pathname).toBe('/u/andromeda/b/' + selectedMoon + '/newspaper')
  expect(target.searchParams.get('clipping')).toBe(printedCorrection.id)
  expect(target.searchParams.get('section')).toBe('article')
  await page.getByRole('button', { name: 'Share clipping' }).click()
  const address = await page
    .getByRole('textbox', { name: 'Public clipping link' })
    .inputValue()
  expect(new URL(address).pathname).toBe(
    '/newspaper/' + binding.universe + '/clippings/' + pressStory.id,
  )
  await withFixtureResponse(page, get(pressApi + '/sections/articles'), () =>
    page
      .getByRole('article')
      .getByRole('link', { name: 'Salvage desk', exact: true })
      .click(),
  )
  await expect(
    page.getByRole('heading', { name: 'Salvage desk', exact: true }),
  ).toBeVisible()
  await expect(page.getByRole('article')).toHaveCount(0)
  const newest = page.getByRole('link', {
    name: /Edition No. 19.*The recyclers return/,
  })
  await expect(newest).toBeVisible()
  await expect(
    page.getByRole('link', { name: /Edition No. 18.*Eight seconds/ }),
  ).toBeVisible()
  const followupPath = pressApi + '/clippings/' + id(759)
  await withFixtureResponse(page, get(followupPath + '/corrections'), () =>
    withFixtureResponse(
      page,
      get(pressApi + '/editions/' + printedCorrection.edition),
      () => withFixtureResponse(page, get(followupPath), () => newest.click()),
    ),
  )
  await expect(
    page
      .getByRole('article')
      .getByRole('heading', { name: 'The recyclers return to an empty field' }),
  ).toBeVisible()
  await expect(
    page.getByRole('link', { name: 'Back to edition No. 19' }),
  ).toHaveAttribute(
    'href',
    '/u/andromeda/b/' +
      selectedMoon +
      '/newspaper?edition=' +
      printedCorrection.edition,
  )
  const sidebar = page.getByRole('complementary', { name: 'Game navigation' })
  await sidebar.getByRole('link', { name: 'Empire', exact: true }).click()
  await expect(page).toHaveURL(
    new URL('/u/andromeda/b/' + selectedMoon + '/overview', page.url()).href,
  )
  await expect(
    page.getByRole('group', { name: 'Planet and resources' }),
  ).toBeVisible()
  const guest = await browser.newContext()
  try {
    const visitor = await guest.newPage()
    await installPrintedCopy(visitor)
    await withFixtureResponse(visitor, get(originalPath + '/corrections'), () =>
      withFixtureResponse(
        visitor,
        get(pressApi + '/editions/' + pressEdition.id),
        () =>
          withFixtureResponse(
            visitor,
            get(pressApi + '/clippings/' + pressStory.id),
            () => visitor.goto(address),
          ),
      ),
    )
    await expect(
      visitor.getByRole('heading', { name: pressEdition.masthead }),
    ).toBeVisible()
    const article = visitor.getByRole('article')
    await expect(
      article.getByRole('heading', { name: pressStory.headline }),
    ).toBeVisible()
    const byline = article.getByRole('link', { name: 'Vera Wake', exact: true })
    await expect(byline).toBeVisible()
    await expect(byline).toHaveAttribute(
      'href',
      '/newspaper/' + binding.universe + '/authors/' + veraId,
    )
    await expect(
      article.getByText('The Record congratulates at most one of them.', {
        exact: false,
      }),
    ).toBeVisible()
    const next = visitor.getByRole('link', {
      name: printedCorrection.headline,
      exact: true,
    })
    const nextPath = pressApi + '/clippings/' + printedCorrection.id
    await withFixtureResponse(visitor, get(nextPath + '/corrections'), () =>
      withFixtureResponse(visitor, get(nextPath), () => next.click()),
    )
    await expect(visitor).toHaveURL(
      new URL(
        '/newspaper/' + binding.universe + '/clippings/' + printedCorrection.id,
        address,
      ).href,
    )
    await expect(
      visitor
        .getByRole('article')
        .getByRole('heading', { name: printedCorrection.headline }),
    ).toBeVisible()
    await expect(
      visitor.getByRole('link', { name: 'Read the original clipping' }),
    ).toHaveAttribute('href', new URL(address).pathname)
    await expect(
      visitor.getByRole('complementary', { name: 'Published corrections' }),
    ).toHaveCount(0)
    await withFixtureResponse(visitor, get(pressApi + '/editions'), () =>
      withFixtureResponse(
        visitor,
        get(pressApi + '/editions/' + printedCorrection.edition),
        () => visitor.getByRole('link', { name: /Back to edition/ }).click(),
      ),
    )
    await expect(
      visitor.getByText('Archived edition No. 19', { exact: true }),
    ).toBeVisible()
    await expect(visitor).toHaveURL(
      new URL(
        '/newspaper/' +
          binding.universe +
          '/editions/' +
          printedCorrection.edition,
        address,
      ).href,
    )
    await expect(
      visitor.getByRole('link', {
        name: printedCorrection.headline,
        exact: true,
      }),
    ).toBeVisible()
  } finally {
    await guest.close()
  }
})

test('a shared clipping opens in the game for voting and a letter to the editor', async ({
  page,
}) => {
  await installGameFixture(page, { protocol: 4 })
  const { letters } = await installPressFixture(page)
  const path = '/clippings/' + pressStory.id
  const feedbackResponse = (r: import('@playwright/test').Response) => {
    if (
      r.request().method() !== 'POST' ||
      new URL(r.url()).pathname !==
        '/v1/universes/' + binding.universe + '/newspaper/query'
    )
      return false
    const { query } = r.request().postDataJSON()
    return query?.type === 'ArticleFeedback' && query.clipping === pressStory.id
  }
  const command =
    (type: string) => (r: import('@playwright/test').Response) => {
      if (
        r.request().method() !== 'POST' ||
        new URL(r.url()).pathname !==
          '/v1/universes/' + binding.universe + '/newspaper/commands'
      )
        return false
      const { action } = r.request().postDataJSON()
      return action?.type === type && action.clipping === pressStory.id
    }
  await withFixtureResponse(
    page,
    (r) =>
      new URL(r.url()).pathname === pressApi + path &&
      r.request().method() === 'GET',
    () => page.goto('/newspaper/' + binding.universe + path),
  )
  await withFixtureResponse(page, feedbackResponse, () =>
    withBootstrapResponse(page, () =>
      page.getByRole('link', { name: 'Give feedback in game' }).click(),
    ),
  )
  const url = new URL(page.url())
  expect(url.pathname).toBe('/u/andromeda/b/' + body.id + '/newspaper')
  expect(url.searchParams.get('clipping')).toBe(pressStory.id)
  expect(url.hash).toBe('#reader-feedback')
  await expect(
    page.getByRole('region', { name: 'Reader feedback' }),
  ).toBeFocused()
  const up = page.getByRole('button', { name: 'Thumbs up', exact: true })
  const down = page.getByRole('button', { name: 'Thumbs down', exact: true })
  const cast = (button: typeof up) =>
    withFixtureResponse(page, feedbackResponse, () =>
      withFixtureResponse(page, command('SetArticleVote'), () =>
        button.click(),
      ),
    )
  await cast(up)
  await expect(up).toHaveAttribute('aria-pressed', 'true')
  await withFixtureResponse(page, feedbackResponse, () =>
    withBootstrapResponse(page, () => page.reload()),
  )
  await expect(up).toHaveAttribute('aria-pressed', 'true')
  await cast(down)
  await expect(down).toHaveAttribute('aria-pressed', 'true')
  await expect(up).toHaveAttribute('aria-pressed', 'false')
  await cast(down)
  await expect(down).toHaveAttribute('aria-pressed', 'false')
  await expect(up).toHaveAttribute('aria-pressed', 'false')
  // The letter action is the next tab stop after the two voting controls.
  await down.focus()
  await page.keyboard.press('Tab')
  const toggle = page.getByRole('button', { name: 'Write to the editor' })
  await expect(toggle).toBeFocused()
  await page.keyboard.press('Enter')
  const letter = page.getByRole('textbox', { name: 'Your letter' })
  await expect(letter).toBeFocused()
  await letter.fill('The eight seconds tell the story.')
  await page.keyboard.press('Tab')
  const attribution = page.getByRole('combobox', { name: /Attribution/ })
  await expect(attribution).toBeFocused()
  await attribution.selectOption('anonymous')
  await page.keyboard.press('Tab')
  await expect(
    page.getByRole('checkbox', { name: 'The paper may print this letter' }),
  ).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(page.getByRole('button', { name: 'Send letter' })).toBeFocused()
  await withFixtureResponse(page, command('WriteToEditor'), () =>
    page.keyboard.press('Enter'),
  )
  await expect(page.getByText('Letter sent.', { exact: true })).toBeVisible()
  await expect(toggle).toBeFocused()
  expect(letters).toEqual([
    {
      type: 'WriteToEditor',
      clipping: pressStory.id,
      body: 'The eight seconds tell the story.',
      anonymous: true,
      may_print: false,
      passage: null,
    },
  ])
})

test('the staff archive keeps a dismissed namesake’s older reporting on the selected moon', async ({
  page,
}) => {
  const moon = id(6)
  await installGameFixture(page, { protocol: 4 })
  await installPressFixture(page)
  await installAuthorFixture(page)
  const articlePath = '/u/andromeda/b/' + moon + '/newspaper'
  const get =
    (path: string, required: Record<string, string> = {}) =>
    (r: import('@playwright/test').Response) => {
      const url = new URL(r.url())
      return (
        r.request().method() === 'GET' &&
        url.pathname === pressApi + path &&
        Object.entries(required).every(
          ([key, val]) => url.searchParams.get(key) === val,
        )
      )
    }
  await withFixtureResponse(page, get('/editions', { limit: '20' }), () =>
    withBootstrapResponse(page, () =>
      page.goto(articlePath + '?section=archive'),
    ),
  )
  await withFixtureResponse(page, get('/authors'), () =>
    page.getByRole('link', { name: 'Staff archive', exact: true }).click(),
  )
  const dismissed = page.getByRole('link', { name: /Vera Wake.*Dismissed/ })
  await withFixtureResponse(page, get('/authors/' + veraId), () =>
    dismissed.click(),
  )
  await expect(
    page.getByText(formerAuthor.dismissal_reason!, { exact: true }),
  ).toBeVisible()
  await expect(
    page.getByRole('link', { name: 'Vera Wake', exact: true }),
  ).toHaveAttribute('href', new RegExp(namesakeId + '$'))
  await withFixtureResponse(
    page,
    get('/authors/' + veraId, { before: authorCursor }),
    () => page.getByRole('link', { name: 'Older articles' }).click(),
  )
  await withFixtureResponse(
    page,
    get('/editions/' + earlierArticle.edition),
    () =>
      withFixtureResponse(page, get('/clippings/' + earlierArticle.id), () =>
        page
          .getByRole('link', { name: new RegExp(earlierArticle.headline) })
          .click(),
      ),
  )
  await expect(
    page.getByRole('heading', { name: earlierArticle.headline }),
  ).toBeVisible()
  await expect(page).toHaveURL(new RegExp(articlePath + '\\?'))
  await expect(
    page.getByRole('link', { name: 'Vera Wake', exact: true }),
  ).toHaveAttribute('href', new RegExp(veraId + '$'))
  await withFixtureResponse(
    page,
    get('/editions/' + earlierArticle.edition),
    () => page.getByRole('link', { name: /Back to edition/ }).click(),
  )
  await expect(
    page.getByText('Archived edition No. 1', { exact: true }),
  ).toBeVisible()
  expect(new URL(page.url()).pathname).toBe(articlePath)
  expect(new URL(page.url()).searchParams.get('edition')).toBe(
    earlierArticle.edition,
  )
})

test('an interview arrives alongside direct mail and accepts an on-record reply in the Inbox', async ({
  page,
}) => {
  await installGameFixture(page, { protocol: 4 })
  await installPressFixture(page)
  await installPressNotices(page)
  await installEmptyMessageMembership(page)
  const address = '/u/andromeda/b/' + id(6) + '/messages'
  const posted =
    (
      path: string,
      match: (input: {
        query: { type: string; archived?: boolean }
        action: {
          type: string
          notice?: string
          interview?: string
          body?: string
        }
      }) => boolean,
    ) =>
    (response: import('@playwright/test').Response) =>
      response.request().method() === 'POST' &&
      new URL(response.url()).pathname ===
        '/v1/universes/' + binding.universe + path &&
      match(response.request().postDataJSON())
  await withFixtureResponse(
    page,
    posted(
      '/social/query',
      (input) => input.query.type === 'PressNotices' && !input.query.archived,
    ),
    () => withBootstrapResponse(page, () => page.goto(address)),
  )
  const inbox = page.getByRole('region', { name: 'Combined inbox' })
  await expect(
    inbox.getByRole('link', { name: 'Open conversation with Nova' }),
  ).toBeVisible()
  const interview = inbox.getByRole('link', {
    name: 'Request for comment · Unread',
  })
  await withFixtureResponse(
    page,
    posted(
      '/social/commands',
      (input) =>
        input.action.type === 'ReadPressNotice' &&
        input.action.notice === noticeId,
    ),
    () => interview.click(),
  )
  await expect(page).toHaveURL(
    new URL(address + '?notice=' + noticeId, page.url()).href,
  )
  await expect(page.getByText(interviewQuestion, { exact: true })).toBeVisible()
  await page.getByLabel('Reply on the record').fill(pressReply)
  await withFixtureResponse(
    page,
    posted(
      '/newspaper/commands',
      (input) =>
        input.action.type === 'Reply' &&
        input.action.interview === interviewId &&
        input.action.body === pressReply,
    ),
    () => page.getByRole('button', { name: 'Send reply' }).click(),
  )
  await expect(
    page.getByLabel('Your reply').getByText(pressReply, { exact: true }),
  ).toBeVisible()
  await page.getByRole('button', { name: 'Back to inbox' }).click()
  await expect(
    inbox.getByRole('link', { name: 'Request for comment', exact: true }),
  ).toBeVisible()
})

test('returning to an open edition adds the new photograph and story without losing the reader’s place', async ({
  page,
}) => {
  await page.clock.pauseAt(new Date('2030-01-01T12:00:00Z'))
  await page.setViewportSize({ width: 390, height: 844 })
  await installPrintedCopy(page)
  const path = pressApi + '/editions/' + pressEdition.id
  const matches = (r: import('@playwright/test').Response) =>
    r.request().method() === 'GET' && new URL(r.url()).pathname === path
  await page.route(
    (url) => url.pathname === path,
    (r) =>
      r.request().method() === 'GET'
        ? r.fulfill({
            json: {
              ...pressIssue,
              articles: [
                { ...pressStory, image: null },
                ...pressIssue.articles.slice(1),
              ],
            },
          })
        : r.fallback(),
  )
  const address =
    '/newspaper/' + binding.universe + '/editions/' + pressEdition.id
  await withFixtureResponse(page, matches, () => page.goto(address))
  const headline = page.getByRole('link', {
    name: pressIssue.articles[1].headline,
    exact: true,
  })
  await headline.focus()
  await headline.evaluate((el) => el.scrollIntoView({ block: 'center' }))
  await expect(headline).toBeFocused()
  const before = await headline.boundingBox()
  const caption =
    'By press time, the only thing waiting at the field was our photographer.'
  const lateStory = {
    ...pressStory,
    id: id(951),
    headline: 'A dispatch from the outer docks',
    image: null,
  }
  let refreshRequests = 0
  let release!: () => void
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  await page.route(
    (url) => url.pathname === path,
    async (route) => {
      if (route.request().method() !== 'GET') return route.fallback()
      refreshRequests++
      await held
      return route.fulfill({
        json: {
          ...pressIssue,
          articles: [
            {
              ...pressStory,
              image: {
                ...pressStory.image!,
                src: '/art/atlas/objects/large-cargo-640.webp',
                caption,
              },
            },
            ...pressIssue.articles.slice(1),
            lateStory,
          ],
        },
      })
    },
  )
  try {
    await page.evaluate(() => window.dispatchEvent(new Event('focus')))
    // Allow the coalesced focus/visibility frame; the periodic poll stays frozen.
    await page.clock.runFor(17)
    await expect.poll(() => refreshRequests).toBe(1)
    await expect(headline).toBeFocused()
    await expect(page.locator('figure')).toHaveCount(0)
    await withFixtureResponse(page, matches, async () => release())
    await expect(page.locator('figcaption')).toHaveText(caption)
    await expect(page.locator('figure img')).toHaveAttribute(
      'src',
      '/art/atlas/objects/large-cargo-640.webp',
    )
    await expect(
      page.getByRole('link', { name: lateStory.headline, exact: true }),
    ).toBeVisible()
    await expect(headline).toBeFocused()
    const after = await headline.boundingBox()
    expect(Math.abs(after!.y - before!.y)).toBeLessThanOrEqual(1)
  } finally {
    release()
  }
})
