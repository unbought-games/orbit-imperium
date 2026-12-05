import type { components } from '../../contracts'
type S = components['schemas']
export type EditionSummary = S['EditionSummary'] & {
  servedAt?: number
  rehearsal?: boolean
}
export type EditionPage = S['EditionPage']
export type PressImage = S['PressImage']
export type Clipping = S['Clipping']
export type Ad = S['PrintedAd']
export type Edition = S['PrintedEdition']
export type Notice = S['PressNotice']
export type Desk = S['PressView']
export type PressQuery = S['PressQuery']
export type Action = S['PressAction']
const sections = [
  'archive',
  'category',
  'article',
  'staff',
  'author',
  'tip',
  'advertise',
  'inbox',
] as const
export type PressSearch = {
  notice?: string
  category?: string
  author?: string
  cursor?: string
  section?: (typeof sections)[number]
  edition?: string
  clipping?: string
  report?: string
  context?: string
  before?: number
}
const uuid = /^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i
export function pressSearch(input: Record<string, unknown>): PressSearch {
  const result: PressSearch = {}
  const section = sections.find((value) => value === input.section)
  if (section) result.section = section
  for (const field of [
    'edition',
    'clipping',
    'report',
    'author',
    'cursor',
    'notice',
  ] as const) {
    const id = input[field]
    if (typeof id === 'string' && uuid.test(id)) result[field] = id
  }
  if (section === 'category') {
    if (typeof input.category === 'string')
      result.category = input.category.trim()
  }
  if (typeof input.context === 'string' && section === 'tip')
    result.context = input.context.slice(0, 200)
  if (
    typeof input.before === 'number' &&
    Number.isSafeInteger(input.before) &&
    input.before > 0
  )
    result.before = input.before
  return result
}
export function clippingPath(universe: string, clipping: string) {
  return (
    '/newspaper/' +
    encodeURIComponent(universe) +
    '/clippings/' +
    encodeURIComponent(clipping)
  )
}
const pressDateFormat = new Intl.DateTimeFormat('en', {
  weekday: 'long',
  month: 'long',
  day: 'numeric',
  year: 'numeric',
  timeZone: 'UTC',
})
export function pressDate(ms: number) {
  return pressDateFormat.format(ms)
}
export function pressArt(src: string | null | undefined) {
  return src &&
    /^\/(?!\/)(?:art|v1)\/[a-zA-Z0-9_.%/-]+$/.test(src) &&
    !src.includes('..')
    ? src
    : undefined
}

export function authorPath(universe: string, author: string, cursor?: string) {
  return (
    '/newspaper/' +
    encodeURIComponent(universe) +
    '/authors/' +
    encodeURIComponent(author) +
    (cursor ? '?' + new URLSearchParams({ before: cursor }) : '')
  )
}
export function authorCursor(value: string | null) {
  return value && uuid.test(value) ? value : undefined
}
export function isRehearsalEdition(
  issue: Pick<EditionSummary, 'published_at' | 'rehearsal' | 'servedAt'>,
) {
  if (issue.rehearsal !== undefined) return issue.rehearsal
  return (
    issue.servedAt !== undefined &&
    Number.isFinite(issue.servedAt) &&
    Math.floor(issue.published_at / 86400000) >
      Math.floor(issue.servedAt / 86400000)
  )
}
export function paperName(masthead: string | undefined, universeName?: string) {
  return (
    masthead?.trim() ||
    (universeName ? 'The ' + universeName + ' Record' : 'The Record')
  )
}

// Older art jobs saved a production credit in place of a caption.
export function printedCaption(caption: string) {
  const text = caption.trim()
  return /^AI-generated editorial illustration (?:based on the published account\.|using game reference artwork for .+\.)$/s.test(
    text,
  )
    ? ''
    : text
}

export function editionPath(universe: string, edition: string) {
  return (
    '/newspaper/' +
    encodeURIComponent(universe) +
    '/editions/' +
    encodeURIComponent(edition)
  )
}

export type PrintedClipping = {
  story: Clipping
  issue: EditionSummary
  corrections: S['ClippingCorrection'][]
}
