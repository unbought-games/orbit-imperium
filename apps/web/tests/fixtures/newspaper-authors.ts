import type { Page } from '@playwright/test'
import type { components } from '../../src/contracts'
import { id } from './game'
import {
  pressApi,
  pressEdition,
  pressStory,
  veraId,
  printedCorrection,
} from './newspaper'
type Author = components['schemas']['PressAuthor']
export const namesakeId = id(813)
export const formerAuthor: Author = {
  id: veraId,
  byline: 'Vera Wake',
  desk: 'salvage',
  kind: 'staff',
  bio: 'Vera measured a battle by who had recyclers in position. Her dispatches followed fuel receipts, salvage crews and the occasional missing moon.',
  hired_at: Date.UTC(2026, 9, 4, 12),
  dismissed_at: Date.UTC(2026, 10, 29, 12),
  dismissal_reason:
    'The editor reassigned the salvage desk after the disputed field report.',
  personnel_clipping: printedCorrection.id,
  predecessor: null,
  successor: { id: namesakeId, byline: 'Vera Wake' },
  article_count: 25,
}
export const namesake: Author = {
  ...formerAuthor,
  id: namesakeId,
  byline: 'Vera Wake',
  desk: 'salvage',
  bio: 'A dockside reporter covering the recycler trade.',
  hired_at: Date.UTC(2026, 10, 29, 12),
  dismissed_at: null,
  dismissal_reason: null,
  personnel_clipping: null,
  predecessor: { id: veraId, byline: 'Vera Wake' },
  successor: null,
  article_count: 0,
}
const profileArticle = {
  id: pressStory.id,
  edition: pressEdition.id,
  published_at: pressEdition.published_at,
  headline: pressStory.headline,
  section: pressStory.section,
  dek: pressStory.dek,
  corrects: null,
}
const more = Array.from({ length: 23 }, (_, index) => ({
  ...profileArticle,
  id: id(830 + index),
  headline: 'Dispatch from salvage field ' + (23 - index),
  published_at: pressEdition.published_at - 86400000 * (index + 1),
}))
export const earlierArticle = {
  ...profileArticle,
  id: id(870),
  headline: 'The first recycler arrived before dawn',
  published_at: pressEdition.published_at - 86400000 * 24,
  edition: id(874),
}
export const authorCursor = more.at(-1)!.id
export async function installAuthorFixture(page: Page) {
  const first = pressApi + '/authors'
  await page.route(
    (url) =>
      url.pathname === first ||
      url.pathname === first + '/' + veraId ||
      url.pathname === first + '/' + namesakeId,
    (r) => {
      if (r.request().method() !== 'GET') return r.fallback()
      const url = new URL(r.request().url())
      if (url.searchParams.get('limit') !== '24') return r.fallback()
      const cursor = url.searchParams.get('before')
      if (url.pathname === first && !cursor)
        return r.fulfill({
          json: { authors: [namesake, formerAuthor], next_before: null },
        })
      if (url.pathname === first + '/' + namesakeId && !cursor)
        return r.fulfill({
          json: { author: namesake, articles: [], next_before: null },
        })
      if (
        url.pathname !== first + '/' + veraId ||
        (cursor && cursor !== authorCursor)
      )
        return r.fallback()
      return r.fulfill({
        json: {
          author: formerAuthor,
          articles: cursor ? [earlierArticle] : [profileArticle, ...more],
          next_before: cursor ? null : authorCursor,
        },
      })
    },
  )
  const oldStory = {
    ...pressStory,
    ...earlierArticle,
    body: 'By the time the dock lights came on, the first recycler was already pulling alongside the field.',
  }
  const olderEdition = {
    ...pressEdition,
    id: earlierArticle.edition,
    published_at: earlierArticle.published_at,
    number: 1,
    articles: [oldStory],
    ads: [],
    figures: [],
    headline: oldStory.headline,
  }
  const paths = new Map<string, unknown>([
    ['/clippings/' + earlierArticle.id, oldStory],
    ['/clippings/' + earlierArticle.id + '/corrections', []],
    ['/editions/' + earlierArticle.edition, olderEdition],
  ])
  await page.route(
    (url) =>
      url.pathname.startsWith(pressApi + '/') &&
      paths.has(url.pathname.slice(pressApi.length)),
    (r) =>
      r.request().method() === 'GET'
        ? r.fulfill({
            json: paths.get(
              new URL(r.request().url()).pathname.slice(pressApi.length),
            ),
          })
        : r.fallback(),
  )
  await page.route(
    (url) =>
      url.pathname === pressApi + '/editions' &&
      url.searchParams.get('limit') === '20',
    (r) =>
      r.request().method() === 'GET'
        ? r.fulfill({
            json: { editions: [pressEdition, olderEdition], next_before: null },
          })
        : r.fallback(),
  )
}
