import { expect, test } from './fixtures/test'
import { binding, id, installGameFixture } from './fixtures/game'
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
  printedCorrection,
} from './fixtures/newspaper'

test('a reader shares the lead clipping with someone outside the game', async ({
  page,
  browser,
}) => {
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
    await expect(
      article.getByText('By Vera Wake', { exact: true }),
    ).toBeVisible()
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
  } finally {
    await guest.close()
  }
})
