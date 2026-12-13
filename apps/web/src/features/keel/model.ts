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
export function utc(at: number, seconds = false) {
  const date = new Date(at)
  const day = date.toLocaleDateString('en-US', {
    month: 'short',
    day: 'numeric',
    timeZone: 'UTC',
  })
  return day + ' at ' + date.toISOString().slice(11, seconds ? 19 : 16) + ' UTC'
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
    : difference(y.bill ?? {}, y.dock, y.installed)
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
