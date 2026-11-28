import { canonical } from '../client-model/commands'
import type { components } from '../contracts'
import { coordinateText } from '../shell/location-address'
import { shipManifest } from './mission-presentation'
type S = components['schemas']
export type DispatchTarget = Pick<
  S['PublicBody4'],
  'id' | 'owner' | 'kind' | 'name'
>

/** An advisory observation can name only the identity confirmed by this quote. */
export function reviewDestination(
  destination: S['MissionDestination4'],
  coordinates: S['Coordinates'],
  target?: DispatchTarget,
  site?: S['TutorialSite4'],
) {
  if (destination.type === 'Site') {
    const matches =
      site?.site.destination.selection.id === destination.selection.id
    return {
      name: matches ? site.title : 'Personal site',
      coordinates: matches ? site.site.destination.coordinates : coordinates,
      kind: 'site' as const,
      owner: undefined,
    }
  }
  if (destination.type !== 'Body')
    return {
      name: destination.type === 'Debris' ? 'Debris field' : 'Empty position',
      coordinates: destination.coordinates,
      kind:
        destination.type === 'Debris'
          ? ('debris' as const)
          : ('planet' as const),
      owner: undefined,
    }
  const matches =
    target?.id === destination.id &&
    target.owner === destination.expected_owner &&
    target.kind === destination.expected_kind
  return {
    name:
      matches && target.name
        ? target.name
        : `${matches ? 'Unnamed' : 'Unknown'} ${destination.expected_kind.toLowerCase()}`,
    coordinates,
    kind:
      destination.expected_kind === 'Moon'
        ? ('moon' as const)
        : ('planet' as const),
    owner: destination.expected_owner,
  }
}

export function dispatchSendLabel(
  intent: S['FleetIntent4'],
  destination: ReturnType<typeof reviewDestination>,
) {
  if (intent.mission === 'Transport' || intent.mission === 'Deploy')
    return `${intent.mission} to ${destination.name} [${coordinateText(destination.coordinates)}]`
  if (intent.attack_group)
    return `Join attack with ${shipManifest(intent.ships)}`
  const count = intent.ships.reduce((sum, ship) => sum + BigInt(ship.count), 0n)
  if (intent.mission === 'DestroyMoon')
    return `Attempt moon destruction with ${count} ${count === 1n ? 'ship' : 'ships'}`
  const verb = {
    Hold: 'Defend',
    Attack: 'Attack',
    Espionage: 'Spy',
    Harvest: 'Harvest',
    Colonize: 'Colonize',
  }[intent.mission]
  const manifest =
    intent.ships.length === 1 ? shipManifest(intent.ships) : `${count} ships`
  return `${verb} with ${manifest}`
}

export const missionReturn = {
  Hold: {
    label: 'Return if surviving',
    note: 'Ships defend during the prepaid hold and return with their cargo. Holding fuel is not refunded. The host can extend the hold with a Depot; you can recall at any time.',
  },
  Transport: {
    label: 'Estimated return',
    note: 'Ships return after delivering cargo.',
  },
  Deploy: {
    label: 'No scheduled return',
    note: 'Successful deployment transfers ships and cargo permanently; half the paid fuel is credited, rounded down.',
  },
  Attack: {
    label: 'Return if surviving',
    note: 'Combat may destroy ships. Only surviving ships return.',
  },
  DestroyMoon: {
    label: 'Return if surviving',
    note: 'Surviving ships return with their cargo and loot if the fleet escapes destruction.',
  },
  Espionage: {
    label: 'Return if surviving',
    note: 'Espionage may enter combat. Only surviving ships return; espionage never loots.',
  },
  Harvest: {
    label: 'Estimated return',
    note: 'Harvest depends on debris remaining at arrival.',
  },
  Colonize: {
    label: 'Return if needed',
    note: 'Success consumes one Colony Ship. Escorts and extra Colony Ships return; a lone successful Colony Ship has no return leg. If colonization fails, the fleet returns.',
  },
} satisfies Record<S['Mission4'], { label: string; note: string }>

export function cargoEstimateNote(fill: S['FleetIntent4']['cargo_fill']) {
  const resources = fill?.groups.flat()
  if (!resources?.length) return undefined
  if (resources.length === 3)
    return 'Cargo amounts are estimates until departure.'
  if (resources.length === 1)
    return `${resources[0]} is estimated until departure.`
  return `${resources[0]} and ${resources[1].toLowerCase()} are estimated until departure.`
}

function flightConditions(quote: S['FleetTerms4']) {
  return {
    ...quote,
    terms_hash: undefined,
    intent: { ...quote.intent, cargo: undefined },
  }
}

export function flightTermsChanged(
  reviewed: S['FleetTerms4'],
  latest: S['FleetTerms4'],
) {
  if (reviewed.terms_hash === latest.terms_hash) return false
  return (
    !reviewed.intent.cargo_fill ||
    canonical(flightConditions(reviewed)) !==
      canonical(flightConditions(latest))
  )
}
