import { universeSlug } from '../client-model/universe-name'
import { linkOptions } from '@tanstack/react-router'
import { catalogSlug } from './catalog-routes'
import type { Page } from './routes'
export function routeTarget(
  universeName: string,
  page: Page,
  body?: string,
  item?: string,
) {
  const universe = universeSlug(universeName)
  const params = { universe }
  const planetParams = () => {
    if (!body) throw new Error('Planet routes require a planet.')
    return { universe, body }
  }
  switch (page) {
    case 'briefing':
      return linkOptions({
        to: '/u/$universe/b/$body/briefing',
        params: planetParams(),
        search: {},
      })
    case 'newspaper':
      return body
        ? linkOptions({
            to: '/u/$universe/b/$body/newspaper',
            params: { universe, body },
            search: {},
          })
        : linkOptions({ to: '/u/$universe/newspaper', params, search: {} })
    case 'overview':
      return body
        ? linkOptions({
            to: '/u/$universe/b/$body/overview',
            params: { universe, body },
            search: {},
          })
        : linkOptions({ to: '/u/$universe/overview', params, search: {} })
    case 'resources':
      return item
        ? linkOptions({
            to: '/u/$universe/b/$body/resources/$item',
            params: { ...planetParams(), item: catalogSlug(item) },
            search: {},
          })
        : linkOptions({
            to: '/u/$universe/b/$body/resources',
            params: planetParams(),
            search: {},
          })
    case 'resource-settings':
      return linkOptions({
        to: '/u/$universe/b/$body/resource-settings',
        params: planetParams(),
        search: {},
      })
    case 'facilities':
      return item
        ? linkOptions({
            to: '/u/$universe/b/$body/facilities/$item',
            params: { ...planetParams(), item: catalogSlug(item) },
            search: {},
          })
        : linkOptions({
            to: '/u/$universe/b/$body/facilities',
            params: planetParams(),
            search: {},
          })
    case 'research':
      return item
        ? linkOptions({
            to: '/u/$universe/b/$body/research/$item',
            params: { ...planetParams(), item: catalogSlug(item) },
            search: {},
          })
        : linkOptions({
            to: '/u/$universe/b/$body/research',
            params: planetParams(),
            search: {},
          })
    case 'shipyard':
      return item
        ? linkOptions({
            to: '/u/$universe/b/$body/shipyard/$item',
            params: { ...planetParams(), item: catalogSlug(item) },
            search: {},
          })
        : linkOptions({
            to: '/u/$universe/b/$body/shipyard',
            params: planetParams(),
            search: {},
          })
    case 'defense':
      return item
        ? linkOptions({
            to: '/u/$universe/b/$body/defense/$item',
            params: { ...planetParams(), item: catalogSlug(item) },
            search: {},
          })
        : linkOptions({
            to: '/u/$universe/b/$body/defense',
            params: planetParams(),
            search: {},
          })
    case 'fleets':
      return item
        ? linkOptions({
            to: '/u/$universe/b/$body/fleets/$item',
            params: { ...planetParams(), item: item },
            search: {},
          })
        : linkOptions({
            to: '/u/$universe/b/$body/fleets',
            params: planetParams(),
            search: {},
          })
    case 'galaxy':
      return linkOptions({
        to: '/u/$universe/b/$body/galaxy',
        params: planetParams(),
        search: {},
      })
    case 'dispatch':
      if (item === 'review')
        return linkOptions({
          to: '/u/$universe/b/$body/dispatch/review',
          params: planetParams(),
          search: {},
        })
      return linkOptions({
        to: '/u/$universe/b/$body/dispatch',
        params: planetParams(),
        search: {},
      })
    case 'messages':
      return body
        ? linkOptions({
            to: '/u/$universe/b/$body/messages',
            params: { universe, body },
            search: {},
          })
        : linkOptions({ to: '/u/$universe/messages', params, search: {} })
    case 'alliance-discover':
      return body
        ? linkOptions({
            to: '/u/$universe/b/$body/alliance/discover',
            params: { universe, body },
            search: {},
          })
        : linkOptions({
            to: '/u/$universe/alliance/discover',
            params,
            search: {},
          })
    case 'alliance-create':
      return body
        ? linkOptions({
            to: '/u/$universe/b/$body/alliance/create',
            params: { universe, body },
            search: {},
          })
        : linkOptions({
            to: '/u/$universe/alliance/create',
            params,
            search: {},
          })
    case 'alliance': {
      if (item) {
        const [section, subsection] = item.split('/')
        if (subsection)
          return body
            ? linkOptions({
                to: '/u/$universe/b/$body/alliance/$item/$section',
                params: { universe, body, item: section, section: subsection },
                search: {},
              })
            : linkOptions({
                to: '/u/$universe/alliance/$item/$section',
                params: { universe, item: section, section: subsection },
                search: {},
              })
        return body
          ? linkOptions({
              to: '/u/$universe/b/$body/alliance/$item',
              params: { universe, body, item },
              search: {},
            })
          : linkOptions({
              to: '/u/$universe/alliance/$item',
              params: { universe, item },
              search: {},
            })
      }
      return body
        ? linkOptions({
            to: '/u/$universe/b/$body/alliance',
            params: { universe, body },
            search: {},
          })
        : linkOptions({ to: '/u/$universe/alliance', params, search: {} })
    }
    case 'high-scores':
      return body
        ? linkOptions({
            to: '/u/$universe/b/$body/high-scores',
            params: { universe, body },
            search: {},
          })
        : linkOptions({ to: '/u/$universe/high-scores', params, search: {} })
    case 'rewards':
      return body
        ? linkOptions({
            to: '/u/$universe/b/$body/rewards',
            params: { universe, body },
            search: {},
          })
        : linkOptions({ to: '/u/$universe/rewards', params, search: {} })
    case 'menu':
      return body
        ? linkOptions({
            to: '/u/$universe/b/$body/menu',
            params: { universe, body },
            search: {},
          })
        : linkOptions({ to: '/u/$universe/menu', params, search: {} })
    case 'settings':
      if (item)
        return body
          ? linkOptions({
              to: '/u/$universe/b/$body/settings/$item',
              params: { universe, body, item },
              search: {},
            })
          : linkOptions({
              to: '/u/$universe/settings/$item',
              params: { universe, item },
              search: {},
            })
      return body
        ? linkOptions({
            to: '/u/$universe/b/$body/settings',
            params: { universe, body },
            search: {},
          })
        : linkOptions({ to: '/u/$universe/settings', params, search: {} })
    case 'combat-simulator':
      return body
        ? linkOptions({
            to: '/u/$universe/b/$body/combat-simulator',
            params: { universe, body },
            search: {},
          })
        : linkOptions({
            to: '/u/$universe/combat-simulator',
            params,
            search: {},
          })
    case 'reports':
      return item
        ? linkOptions({
            to: '/u/$universe/b/$body/reports/$item',
            params: { ...planetParams(), item },
            search: {},
          })
        : linkOptions({
            to: '/u/$universe/b/$body/reports',
            params: planetParams(),
            search: {},
          })
  }
}
