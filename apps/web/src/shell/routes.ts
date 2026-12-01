import { isAllianceDestination } from '../features/alliances/navigation'
import {
  isSettingsSection,
  settingsSectionAvailable,
} from './settings-navigation-model'
import { catalogPages, resolveCatalogItem } from './catalog-routes'
import { universeSlug } from '../client-model/universe-name'
import type { BoundView } from '../client-model/commands'
export type Page =
  | 'newspaper'
  | 'menu'
  | 'rewards'
  | 'overview'
  | 'briefing'
  | 'resources'
  | 'resource-settings'
  | 'facilities'
  | 'research'
  | 'shipyard'
  | 'defense'
  | 'settings'
  | 'fleets'
  | 'dispatch'
  | 'reports'
  | 'combat-simulator'
  | 'galaxy'
  | 'high-scores'
  | 'alliance'
  | 'alliance-create'
  | 'alliance-discover'
  | 'messages'
export type Destination = {
  universe?: string
  page: Page | null
  body?: string
  item?: string
}
export type Route = {
  page: Page
  body: string | null
  item: string | null
  available: boolean
  reason: string
}
export const bodyPages: Page[] = [
  'overview',
  'newspaper',
  'briefing',
  'resources',
  'resource-settings',
  'facilities',
  'shipyard',
  'defense',
  'research',
  'fleets',
  'galaxy',
  'dispatch',
  'reports',
]
export function validateBodySearch(search: Record<string, unknown>): {
  body?: string
} {
  if (search.body === undefined) return {}
  if (typeof search.body !== 'string' || !search.body.trim())
    throw new Error('This address contains an invalid funding planet.')
  return { body: search.body }
}
// These are domain checks against confirmed state. TanStack owns URL matching.
export function resolveDestination(
  destination: Destination,
  view: BoundView,
): Route {
  const unavailable = (reason: string): Route => ({
    page: 'overview',
    body: null,
    item: null,
    available: false,
    reason,
  })
  if (destination.universe !== view.binding.universe)
    return unavailable(
      'This universe is unavailable. Choose your current universe below.',
    )
  const { page, item } = destination
  if (!page)
    return unavailable('This destination is not available in this universe.')
  if (!destination.body && bodyPages.includes(page) && page !== 'overview')
    return unavailable('This destination requires an accessible planet.')
  const body = destination.body ?? view.bodies[0]?.id ?? null
  if (destination.body && !view.bodies.some((b) => b.id === destination.body))
    return unavailable(
      'Planet unavailable. This address does not identify a planet you can access.',
    )
  if (page === 'newspaper' && view.protocol !== 4)
    return unavailable('This destination is unavailable.')
  if (page === 'combat-simulator' && view.protocol !== 4)
    return unavailable('Combat Simulator is unavailable in this universe.')
  if (page === 'briefing' && view.protocol !== 4)
    return unavailable('Briefing is unavailable in this universe.')
  if (
    (page === 'alliance' ||
      page === 'alliance-create' ||
      page === 'alliance-discover') &&
    view.protocol !== 4
  )
    return unavailable('Alliances are unavailable in this universe.')
  if (page === 'messages' && view.protocol !== 4)
    return unavailable('The inbox is unavailable in this universe.')
  if (page === 'high-scores' && view.protocol !== 4)
    return unavailable('High Scores are unavailable in this universe.')
  if (page === 'facilities' && view.protocol === 2)
    return unavailable('This destination requires supported facilities.')
  if (page === 'resource-settings' && view.protocol === 2)
    return unavailable('Resource settings are unavailable for this planet.')
  const capability =
    page === 'galaxy'
      ? 'Galaxy'
      : page === 'research'
        ? 'Research'
        : ['shipyard', 'defense'].includes(page)
          ? 'Manufacturing'
          : ['fleets', 'dispatch', 'reports'].includes(page)
            ? 'Transport'
            : null
  if (
    capability &&
    !view.capabilities.some((c) => c.capability === capability && c.enabled)
  )
    return unavailable('This destination is not available in this universe.')
  const catalogItem =
    item && catalogPages.includes(page)
      ? resolveCatalogItem(page, item, view)
      : null
  if (item && catalogPages.includes(page) && !catalogItem)
    return unavailable('This catalog item is unavailable in this universe.')
  if (page === 'alliance' && item && !isAllianceDestination(item))
    return unavailable('This alliance section is not available.')
  if (page === 'settings' && item) {
    if (!isSettingsSection(item))
      return unavailable('This settings section is not available.')
    if (!settingsSectionAvailable(item, view.protocol))
      return unavailable(
        'This settings section is unavailable in this universe.',
      )
  }
  if (
    item &&
    page !== 'settings' &&
    page !== 'alliance' &&
    !catalogPages.includes(page) &&
    !(view.protocol === 4
      ? page === 'reports'
        ? /^[0-9a-f-]{36}$/.test(item)
        : view.missions.fleets.some((f) => f.id === item) ||
          (page === 'fleets' &&
            view.missiles?.some((f) => f.outgoing && f.id === item))
      : (page === 'fleets' ? view.fleets : view.reports).some(
          (x) => x.id === item,
        ))
  )
    return unavailable(
      'This item is unavailable or outside the current authorized view.',
    )
  if (
    !body &&
    page !== 'menu' &&
    page !== 'rewards' &&
    page !== 'settings' &&
    page !== 'combat-simulator' &&
    page !== 'high-scores' &&
    page !== 'alliance' &&
    page !== 'alliance-create' &&
    page !== 'alliance-discover' &&
    page !== 'messages'
  )
    return unavailable('No planet is available for this membership.')
  return {
    page,
    body,
    item: catalogItem ?? item ?? null,
    available: true,
    reason: '',
  }
}

// Browser identity is a current name only; UUID and former-name URLs are invalid.
export function resolveNamedDestination(
  destination: Destination,
  view: BoundView,
  universeName: string,
): Route {
  return resolveDestination(
    {
      ...destination,
      universe:
        destination.universe === universeSlug(universeName)
          ? view.binding.universe
          : undefined,
    },
    view,
  )
}
