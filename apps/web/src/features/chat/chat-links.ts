import {
  coordinateText,
  parseLocationLink,
  readAddress,
  type LocationKind,
} from '../../shell/location-address'
import { readCoordinates } from '../../shell/galaxy-location'
import { universeSlug } from '../../client-model/universe-name'
import type { SharedReport } from '../../adapters/report-sharing'

type Token =
  | { type: 'text'; text: string }
  | { type: 'bold' | 'italic'; children: Token[] }
  | {
      type: 'coordinate'
      at: NonNullable<ReturnType<typeof readAddress>>
      target?: LocationKind
    }
  | {
      type: 'shared' | 'private' | 'link' | 'alliance'
      url: string
      label: string
      id: string
    }
const uuid = /^[\da-f]{8}(?:-[\da-f]{4}){3}-[\da-f]{12}$/i
const destinations: Record<string, string> = {
  newspaper: 'Universe newspaper',
  galaxy: 'Galaxy',
  fleets: 'Fleet activity',
  overview: 'Empire overview',
  shipyard: 'Shipyard',
  research: 'Research',
  alliance: 'Alliance',
  highscores: 'High scores',
}
function gameLink(
  text: string,
  origin: string,
  universe: string,
  universeId?: string,
): Token {
  const plain: Token = { type: 'text', text }
  let url: URL
  try {
    url = new URL(text, origin)
  } catch {
    return plain
  }
  if (url.origin !== origin || url.username || url.password) return plain
  const loc = parseLocationLink(text, origin, universe)
  if (loc)
    return { type: 'coordinate', at: loc.coordinates, target: loc.target }
  const [, root, ...parts] = url.pathname.split('/')
  const id = parts.at(-1) ?? ''
  const shared =
    root === 'reports' &&
    parts.length === 2 &&
    parts[0] === 'shared' &&
    uuid.test(id)
  if (shared)
    return { type: 'shared', url: url.href, id, label: 'Shared report' }
  if (
    root === 'alliances' &&
    parts.length === 2 &&
    parts[0] === universeId &&
    uuid.test(id)
  ) {
    return { type: 'alliance', url: url.href, id, label: 'Alliance profile' }
  }
  if (
    root === 'newspaper' &&
    (parts[0] === universeSlug(universe) || parts[0] === universeId)
  ) {
    const labels: Record<string, string> = {
      editions: 'Newspaper edition',
      clippings: 'Newspaper clipping',
      authors: 'Newsroom',
      sections: 'Newspaper sections',
    }
    if (labels[parts[1]])
      return { type: 'link', url: url.href, id, label: labels[parts[1]] }
  }
  if (root === 'commemorations' && parts.length === 1 && uuid.test(id))
    return { type: 'link', url: url.href, id, label: 'Commemorated battle' }
  if (
    root === 'profiles' &&
    parts.length === 2 &&
    parts[0] === 'empire' &&
    uuid.test(id)
  )
    return { type: 'link', url: url.href, id, label: 'Empire profile' }
  if (root !== 'u' || parts[0] !== universeSlug(universe)) return plain
  const pages = parts.slice(parts[1] === 'b' ? 3 : 1)
  if (pages[0] === 'reports' && pages.length === 2 && uuid.test(id))
    return { type: 'private', url: url.href, id, label: 'Private report' }
  const label = destinations[pages[0]]
  return label ? { type: 'link', url: url.href, id, label } : plain
}

export function chatTokens(
  text: string,
  origin: string,
  universe: string,
  universeId?: string,
  format = true,
): Token[] {
  const tokens: Token[] = []
  const pattern =
    /https?:\/\/[^\s<>*]+|\*\*[^*\n]+\*\*|\*[^*\n]+\*|(?<![\w:])(?:\[\d+:\d+:\d+\]|\d+:\d+:\d+)(?![\w:])/gi
  let end = 0
  for (const match of text.matchAll(pattern)) {
    const raw = match[0]
    if (match.index > end)
      tokens.push({ type: 'text', text: text.slice(end, match.index) })
    end = match.index + raw.length
    if (/^https?:/i.test(raw)) {
      const url = raw.replace(/[.,!?;)\]]+$/, '')
      tokens.push(gameLink(url, origin, universe, universeId))
      if (url !== raw)
        tokens.push({ type: 'text', text: raw.slice(url.length) })
    } else if (format && raw.startsWith('*')) {
      const n = raw.startsWith('**') ? 2 : 1
      tokens.push({
        type: n === 2 ? 'bold' : 'italic',
        children: chatTokens(
          raw.slice(n, -n),
          origin,
          universe,
          universeId,
          false,
        ),
      })
    } else {
      const at = readAddress(raw.replace(/^\[|\]$/g, ''))
      tokens.push(at ? { type: 'coordinate', at } : { type: 'text', text: raw })
    }
  }
  if (end < text.length) tokens.push({ type: 'text', text: text.slice(end) })
  return tokens
}
export function flattenChat(tokens: Token[]): Token[] {
  return tokens.flatMap((t) =>
    'children' in t ? flattenChat(t.children) : [t],
  )
}
export function snippetText(tokens: Token[]) {
  return flattenChat(tokens)
    .map((t) =>
      t.type === 'coordinate'
        ? '[' + coordinateText(t.at) + ']'
        : 'label' in t
          ? t.label
          : 'text' in t
            ? t.text
            : '',
    )
    .join('')
    .replace(/\s+/g, ' ')
    .trim()
}
export function sharedReportLabel(report: SharedReport) {
  const { payload } = report
  const name = {
    Combat: 'Combat report',
    Espionage: 'Espionage report',
    ContactLost: 'Contact lost report',
  }[payload.kind]
  const target = payload.target
  const at =
    report.options.include_coordinates &&
    readCoordinates(
      payload.kind === 'Espionage' &&
        target &&
        typeof target === 'object' &&
        'coordinates' in target
        ? target.coordinates
        : target,
    )
  return at ? name + ' at [' + coordinateText(at) + ']' : name
}
