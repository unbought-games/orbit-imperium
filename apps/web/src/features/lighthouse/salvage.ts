import { attackGroupStatus } from '../attack-group-model'
import type { components } from '../../contracts'
import type { Briefing } from '../salvage/actions'
import { resourceNames } from '../../client-model/resources'
import { yardPlan, type Stock } from '../keel/model'
type S = components['schemas']
export type Scene = NonNullable<Briefing['lighthouse']>
export type Field = S['PublicDebris4']

export function matchHull(data: Briefing, estimate: Stock) {
  const y = data.keel
  if (!y?.bill) return
  const { hull } = yardPlan(y)
  return Object.fromEntries(
    resourceNames.map((k) => [k, Math.min(hull[k] ?? 0, estimate[k] ?? 0)]),
  ) as Stock
}
export function fieldAmounts(field: Field): Stock {
  return {
    metal: Number(field.metal),
    crystal: Number(field.crystal),
    deuterium: Number(field.deuterium ?? 0),
  }
}
export function samePlace(a: S['Coordinates'], b: S['Coordinates']) {
  return (
    a.galaxy === b.galaxy && a.system === b.system && a.position === b.position
  )
}
export function recoveryQuote(quote: S['FleetTerms4']) {
  const n =
    quote.intent.ships.find((s) => s.ship_type === 'Recycler')?.count ?? '0'
  const limit =
    BigInt(n) * BigInt(quote.cargo_profile?.harvest_per_recycler ?? 20000)
  const space = BigInt(quote.maximum_payload) / 1000000n
  return {
    capacity: limit < space ? limit : space,
    duration: quote.duration_ms,
    fuel: BigInt(quote.fuel) / 1000000n,
  }
}

export function invitationLabel(
  group: S['AttackGroup4'],
  now: number,
  viewer: string,
) {
  const status = attackGroupStatus(group, now)
  if (!status.open || group.members.length >= 16) return status.label
  if (status.owners >= 5 && !group.members.some((m) => m.owner === viewer))
    return 'Captain limit reached'
  return status.canJoin ? 'Joining open' : 'Invitation unavailable'
}
