import type { components } from '../../contracts'
import { resourceNames } from '../../client-model/resources'
type S = components['schemas']
export type Yard = S['S001Keel']
export type Stock = S['S001KeelResources']
export type Receipt = S['S001KeelReceipt']
const hour = 3600000
export const cutoff = Date.UTC(2027, 0, 3, 15)
export function shift(at: number) {
  return at > cutoff ? null : Math.ceil((at + 3 * hour) / (6 * hour)) * 6 * hour
}
export function has(s: Stock) {
  return resourceNames.some((k) => (s[k] ?? 0) > 0)
}
export function difference(total: Stock, ...allocated: Stock[]): Stock {
  return Object.fromEntries(
    resourceNames.map((k) => [
      k,
      Math.max(
        0,
        (total[k] ?? 0) -
          allocated.reduce((sum, lot) => sum + (lot[k] ?? 0), 0),
      ),
    ]),
  )
}
export function needs(y: Yard, defenses = false) {
  return defenses
    ? y.finishes_at
      ? {}
      : difference(y.battery, y.sponsored)
    : difference(y.ark?.capacity ?? y.bill ?? {}, y.dock, y.installed)
}
export function forecast(y: Yard, intent: S['FleetIntent4'], at: number) {
  const stock = Object.fromEntries(
    resourceNames.map((k) => [k, Number(BigInt(intent.cargo[k]) / 1000000n)]),
  )
  const required = needs(y, intent.keel_defenses)
  const returned = at > cutoff ? stock : difference(stock, required)
  const accepted = difference(stock, returned)
  return { accepted, returned, remaining: difference(required, accepted) }
}

export type Ark = S['S001Ark']
export function yardPlan(y: Yard) {
  const bill = y.bill ?? {}
  const hull = difference(bill, y.installed, y.dock)
  const extra = difference(needs(y), hull)
  const next = has(hull) ? hull : has(extra) ? extra : needs(y, true)
  const call = has(hull)
    ? 'Hull'
    : has(extra)
      ? 'Shield & reserve'
      : 'Station defenses'
  const lit = !!bill.crystal && (y.installed.crystal ?? 0) >= bill.crystal
  const sections = (k: keyof Stock, n: number) =>
    Math.min(
      n,
      Math.floor((n * (y.installed[k] ?? 0)) / Math.max(1, bill[k] ?? 1)),
    )
  return {
    next,
    call,
    lit,
    extra,
    hull,
    frame: sections('metal', 10),
    cabins: sections('crystal', 10),
    engines: sections('deuterium', 4),
  }
}

export function cargoEffect(y: Yard, load: Stock) {
  const a = y.ark
  if (!a) return
  const onHand = (k: keyof Stock) => (y.installed[k] ?? 0) + (y.dock[k] ?? 0)
  const points = (k: 'crystal' | 'deuterium', cost: number, added: number) =>
    Math.floor(Math.max(0, onHand(k) + added - (a.bill[k] ?? 0)) / cost) *
    a.odds.step
  const bonus = (k: 'crystal' | 'deuterium', cost: number) =>
    points(k, cost, load[k] ?? 0) - points(k, cost, 0)
  const hull = yardPlan(y).hull
  return {
    completes: has(hull) && !has(difference(hull, load)),
    bonus:
      bonus('crystal', a.odds.shield_cost) +
      bonus('deuterium', a.odds.fuel_cost),
  }
}

export function guardHours(y: Yard) {
  if (!y.next_shift || !y.observed_at) return 4
  const wait = y.next_shift - y.observed_at
  return ([1, 2, 4, 8, 16, 32] as const).find((h) => h * hour > wait) ?? 32
}

export function cargoProgress(y: Yard) {
  return resourceNames.map((resource) => {
    const goal = y.bill?.[resource] ?? 0
    const installed = Math.min(goal, y.installed[resource] ?? 0)
    const waiting = Math.min(goal - installed, y.dock[resource] ?? 0)
    return {
      resource,
      goal,
      installed,
      waiting,
      needed: goal - installed - waiting,
    }
  })
}

export function stationLog(y: Yard) {
  return [
    ...(y.history ?? []).map((load) => ({
      type: 'load' as const,
      at: load.at,
      load,
    })),
    ...(y.shifts ?? []).map((shift) => ({
      type: 'shift' as const,
      at: shift.at,
      shift,
    })),
    ...(y.watch ?? []).map((flight) => ({
      type: 'flight' as const,
      at: flight.at,
      flight,
    })),
    ...(y.ark?.events ?? []).map((event) => ({
      type: 'event' as const,
      at: event.at,
      event,
    })),
  ].sort((a, b) => b.at - a.at)
}
