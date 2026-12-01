import type { Page } from '@playwright/test'
import type {
  Action,
  Clipping,
  Desk,
  Edition,
  EditionSummary,
} from '../../src/features/newspaper/model'
import { binding, id, matchesFixtureContext } from './game'

export const pressApi =
  '/v1/public/universes/' + binding.universe + '/newspaper'
export const pressEdition: EditionSummary = {
  id: id(750),
  number: 18,
  published_at: Date.UTC(2026, 10, 29, 12),
  masthead: 'The Andromeda Record',
  headline: 'Eight seconds of debris. Three pilots claim the salvage.',
}
export const veraId = id(802)
export const pressStory: Clipping = {
  author_id: veraId,
  id: id(751),
  edition: pressEdition.id,
  byline: 'Vera Wake',
  section: 'Salvage desk',
  headline: pressEdition.headline,
  dek: 'A debris field vanished before most captains could plot a course. The recyclers were already there.',
  body: 'At 03:14 the field appeared. Eight seconds later it was gone. Whoever sent the recyclers may contact this desk if they object to the word professional.\nThree readers have claimed the salvage. The Record congratulates at most one of them.',
  image: {
    src: '/art/atlas/objects/recycler-640.webp',
    alt: 'A recycler with its forward salvage arms extended',
    caption:
      'A recycler’s forward arms collect debris on approach. Ship registry illustration.',
  },
  corrects: null,
}
export const pressIssue: Edition = {
  ...pressEdition,
  articles: [
    pressStory,
    {
      ...pressStory,
      id: id(752),
      author_id: id(803),
      byline: 'Pip Bell',
      section: 'Community',
      headline: 'A seventh moonshot, on the house',
      dek: 'The partners have pencilled in another attempt for Sunday.',
      image: null,
    },
  ],
  figures: [
    { label: 'New colonies', value: '14' },
    { label: 'New moons', value: '3' },
  ],
  ads: [
    {
      id: id(753),
      author: id(800),
      author_name: 'Nova',
      kind: 'Classified',
      headline: 'Deuterium for the return trip',
      body: 'Selling fuel in galaxy two. Flexible collection times.',
      artwork: null,
      clipping: null,
    },
  ],
}
export const printedCorrection: Clipping = {
  ...pressStory,
  id: id(754),
  author_id: id(804),
  edition: id(755),
  section: 'Corrections',
  headline: 'Two pilots claimed the salvage',
  dek: '',
  image: null,
  byline: 'M. Vell',
  body: 'We counted one transmission twice. Two pilots contacted the salvage desk.',
  corrects: pressStory.id,
}
const salvageFollowup: Clipping = {
  ...pressStory,
  id: id(759),
  edition: printedCorrection.edition,
  headline: 'The recyclers return to an empty field',
}
const correctionEdition: Edition = {
  ...pressIssue,
  id: printedCorrection.edition,
  number: 19,
  published_at: pressEdition.published_at + 86_400_000,
  headline: printedCorrection.headline,
  articles: [printedCorrection, salvageFollowup],
  ads: [],
  figures: [],
}
const latestGuestEdition: EditionSummary = {
  id: id(757),
  number: 20,
  published_at: Date.UTC(2026, 11, 1, 12),
  masthead: pressEdition.masthead,
  headline: 'A new moon for the outer worlds',
}
export const pressDesk: Desk = {
  closes_at: Date.UTC(2026, 10, 30, 12),
  placement: null,
  unread: 0,
  notices: [],
  next_before: null,
  attachment: null,
}

export async function installPrintedCopy(page: Page) {
  await page.route(
    (url) =>
      url.pathname === pressApi + '/editions' &&
      url.searchParams.get('limit') === '1',
    (r) =>
      r.request().method() === 'GET'
        ? r.fulfill({
            json: { editions: [latestGuestEdition], next_before: null },
          })
        : r.fallback(),
  )
  await page.route(
    (url) =>
      url.pathname === pressApi + '/sections/articles' &&
      url.searchParams.get('section') === 'Salvage desk' &&
      !url.searchParams.has('before'),
    (route) =>
      route.request().method() === 'GET'
        ? route.fulfill({
            json: {
              items: [
                {
                  id: salvageFollowup.id,
                  edition: salvageFollowup.edition,
                  headline: salvageFollowup.headline,
                  section: salvageFollowup.section,
                  byline: salvageFollowup.byline,
                  edition_number: 19,
                  published_at: correctionEdition.published_at,
                },
                {
                  id: pressStory.id,
                  edition: pressStory.edition,
                  headline: pressStory.headline,
                  section: pressStory.section,
                  byline: pressStory.byline,
                  edition_number: 18,
                  published_at: pressEdition.published_at,
                },
              ],
              next_before: null,
            },
          })
        : route.fallback(),
  )
  const copies = new Map<string, unknown>([
    ['/editions/' + pressEdition.id, pressIssue],
    ['/editions/' + correctionEdition.id, correctionEdition],
    ['/clippings/' + pressStory.id, pressStory],
    ['/clippings/' + salvageFollowup.id, salvageFollowup],
    ['/clippings/' + salvageFollowup.id + '/corrections', []],
    ['/clippings/' + printedCorrection.id, printedCorrection],
    [
      '/clippings/' + pressStory.id + '/corrections',
      [{ id: printedCorrection.id, headline: printedCorrection.headline }],
    ],
    ['/clippings/' + printedCorrection.id + '/corrections', []],
  ])
  await page.route(
    (url) =>
      url.pathname.startsWith(pressApi + '/') &&
      copies.has(url.pathname.slice(pressApi.length)),
    (route) =>
      route.request().method() === 'GET'
        ? route.fulfill({
            json: copies.get(
              new URL(route.request().url()).pathname.slice(pressApi.length),
            ),
          })
        : route.fallback(),
  )
}
export async function installPressFixture(page: Page) {
  await installPrintedCopy(page)
  const votes = new Map<string, 'Up' | 'Down'>()
  const letters: Extract<Action, { type: 'WriteToEditor' }>[] = []
  await page.route(
    (url) =>
      url.pathname ===
      '/v1/universes/' + binding.universe + '/newspaper/commands',
    (route) => {
      if (
        route.request().method() !== 'POST' ||
        route.request().headers()['x-csrf-token'] !== 'fixture'
      )
        return route.fallback()
      const { context, action, command_id } = route.request().postDataJSON()
      if (!matchesFixtureContext(context) || action?.clipping !== pressStory.id)
        return route.fallback()
      if (action.type === 'SetArticleVote') {
        if (action.vote === null) votes.delete(action.clipping)
        else if (action.vote === 'Up' || action.vote === 'Down')
          votes.set(action.clipping, action.vote)
        else return route.fallback()
      } else if (action.type === 'WriteToEditor') letters.push(action)
      else return route.fallback()
      return route.fulfill({
        json: {
          command_id,
          id: action.type === 'SetArticleVote' ? action.clipping : id(769),
        },
      })
    },
  )
  await page.route(
    (url) =>
      url.pathname === '/v1/universes/' + binding.universe + '/social/query',
    (route) => {
      if (route.request().method() !== 'POST') return route.fallback()
      const { query, context } = route.request().postDataJSON()
      if (
        !matchesFixtureContext(context) ||
        query?.type !== 'PressNotices' ||
        query.cursor
      )
        return route.fallback()
      return route.fulfill({
        json: {
          ...context,
          conversations: [],
          messages: [],
          circulars: [],
          contacts: [],
          contact: null,
          next_cursor: null,
          press_notices: [],
        },
      })
    },
  )

  await page.route(
    (url) => url.pathname === '/v1/auth/config',
    (r) =>
      r.request().method() === 'GET'
        ? r.fulfill({
            json: {
              mode: 'local',
              universes: [{ universe: binding.universe, name: 'Andromeda' }],
              newspaper: true,
            },
          })
        : r.fallback(),
  )
  await page.route(
    (url) =>
      url.pathname === pressApi + '/editions' &&
      url.searchParams.get('limit') === '1',
    (r) =>
      r.request().method() === 'GET'
        ? r.fulfill({ json: { editions: [pressEdition], next_before: null } })
        : r.fallback(),
  )
  await page.route(
    (url) =>
      url.pathname === '/v1/universes/' + binding.universe + '/newspaper/query',
    (r) => {
      if (
        r.request().method() !== 'POST' ||
        r.request().headers()['x-csrf-token'] !== 'fixture'
      )
        return r.fallback()
      const { context, query } = r.request().postDataJSON()
      if (
        matchesFixtureContext(context) &&
        query.type === 'ArticleFeedback' &&
        typeof query.clipping === 'string'
      )
        return r.fulfill({
          json: { ...pressDesk, vote: votes.get(query.clipping) },
        })
      return matchesFixtureContext(context) && query.type === 'Desk'
        ? r.fulfill({ json: pressDesk })
        : r.fallback()
    },
  )
  return { letters }
}
