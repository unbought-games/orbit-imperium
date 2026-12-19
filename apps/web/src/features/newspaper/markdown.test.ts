import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import { ArticleCopy, InlineCopy } from './markdown'
import { printedText } from './printed-text'
import type { Clipping } from './model'

const player = '00000000-0000-4000-8000-000000000012'
const mentions: Clipping['mentions'] = [
  {
    player,
    name: 'Red Star',
    insignia: {
      recipe: {
        version: 1,
        symbol: 'compass',
        foreground: '#ffffff',
        background: '#123456',
      },
      asset_url: '/v1/media/insignias/compass/' + 'a'.repeat(64) + '.svg',
    },
  },
]

it('links and marks the first resolved mention only, even across blocks', () => {
  const body =
    'Red Star vs. `Red Star` and `Unlisted`.\n\n> `Red Star`’s *first* **win**.'
  const html = renderToStaticMarkup(
    createElement(ArticleCopy, { body, mentions }),
  )
  expect(html.match(/href=/g)).toHaveLength(1)
  expect(html).toContain('href="/profiles/empire/' + player + '"')
  expect(html.match(/data-shape="shield"/g)).toHaveLength(1)
  expect(html).toContain('<p>Red Star vs. <a')
  expect(html).toContain(' and Unlisted.')
  expect(html).toMatch(/<blockquote><p><span [^>]+>Red Star<\/span>’s/)
  expect(html).toContain('’s <em>first</em> <strong>win</strong>')
  expect(printedText(body, 'body')).toBe(
    'Red Star vs. Red Star and Unlisted. Red Star’s first win.',
  )
  const plain = renderToStaticMarkup(createElement(ArticleCopy, { body }))
  expect(plain).not.toMatch(/href=|data-shape=|`/)
})

it('keeps teaser headlines and authored links free of nested player links', () => {
  const copy = 'Meet [`Red Star`](https://example.org)'
  const headline = renderToStaticMarkup(
    createElement(InlineCopy, { children: copy }),
  )
  expect(headline).toBe('Meet Red Star')
  const article = renderToStaticMarkup(
    createElement(ArticleCopy, { body: copy, mentions }),
  )
  expect(article).toContain('href="https://example.org"')
  expect(article).not.toContain('/profiles/')
})

it('prints lists and code safely without accepting HTML, image beacons or script links', () => {
  const body = [
    '- <script>alert(1)</script>',
    '- [bad](javascript:alert)',
    '- ![caption](https://example.org/tracker)',
    '',
    '~~~',
    '`Red Star`',
    '~~~',
  ].join('\n')
  const html = renderToStaticMarkup(
    createElement(ArticleCopy, { body, mentions }),
  )
  expect(html).toContain('<ul><li>&lt;script&gt;')
  expect(html).toContain('<pre><code>`Red Star`')
  expect(html).not.toMatch(/<script|<img|href=|tracker/)
})

it('counts introductions by player, including players without emblems, and resets per article', () => {
  const names = [
    ...mentions,
    { name: 'Star', player: '00000000-0000-4000-8000-000000000013' },
  ]
  const body =
    '[`Star`](https://example.org)\n\n`Star` meets `Red Star`.\n\n`Star` stays.'
  const print = () =>
    renderToStaticMarkup(createElement(ArticleCopy, { body, mentions: names }))
  const html = print()
  expect(html.match(/href="\/profiles\/empire\//g)).toHaveLength(2)
  expect(html).toContain('<p><a class=')
  expect(html).toContain('>Star</a> meets <a')
  expect(html).toContain('>Star</span> stays.')
  expect(print()).toBe(html)
})

it('keeps single line breaks and a quoted name adjacent to its punctuation', () => {
  const body = 'First line.\n(`Red Star`) returned.'
  const html = renderToStaticMarkup(
    createElement(ArticleCopy, { body, mentions }),
  )
  expect(html).toContain('First line.<br/>(')
  expect(html.replace(/<[^>]+>/g, '')).toBe('First line.(Red Star) returned.')
})

it.each(['10. ', '- ', '# '])(
  'preserves the inline headline prefix %s in titles and quotations',
  (prefix) => {
    const headline = prefix + '**Ships** from `Red Star`'
    const title = prefix + 'Ships from Red Star'
    expect(printedText(headline)).toBe(title)
    expect(printedText(headline, 'body')).toBe('Ships from Red Star')
  },
)
