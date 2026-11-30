import type { components } from '../../contracts'
type S = components['schemas']
export type EditionSummary = S['EditionSummary']
export type EditionPage = S['EditionPage']
export type PressImage = S['PressImage']
export type Clipping = S['Clipping']
export type Ad = S['PrintedAd']
export type Edition = S['PrintedEdition']
export type Notice = S['PressNotice']
export type Desk = S['PressView']
export type PressQuery = S['PressQuery']
export type Action = S['PressAction']
const sections = ['archive', 'article', 'tip', 'advertise', 'inbox'] as const
export type PressSearch = {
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
  for (const field of ['edition', 'clipping', 'report'] as const) {
    const id = input[field]
    if (typeof id === 'string' && uuid.test(id)) result[field] = id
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
export function pressDate(ms: number) {
  return new Intl.DateTimeFormat('en', {
    weekday: 'long',
    month: 'long',
    day: 'numeric',
    year: 'numeric',
    timeZone: 'UTC',
  }).format(ms)
}
export function pressArt(src: string | null | undefined) {
  return src &&
    /^\/(?!\/)(?:art|v1)\/[a-zA-Z0-9_.%/-]+$/.test(src) &&
    !src.includes('..')
    ? src
    : undefined
}
