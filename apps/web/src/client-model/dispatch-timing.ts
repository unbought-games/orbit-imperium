import type { components } from '../contracts'
import { dispatchQuantity } from './dispatch-validation'
type S = components['schemas']

export const fleetSpeed = { min: 10, max: 100, step: 5 } as const
export const fleetSpeedOptions = Array.from(
  { length: (fleetSpeed.max - fleetSpeed.min) / fleetSpeed.step + 1 },
  (_, index) => fleetSpeed.max - index * fleetSpeed.step,
)

/** Preserve seconds when comparing speed choices and round-trip timing. */
export function flightDuration(milliseconds: number): string {
  let seconds = Math.ceil(milliseconds / 1000)
  const parts: string[] = []
  for (const [unit, size] of [
    ['d', 86400],
    ['h', 3600],
    ['m', 60],
    ['s', 1],
  ] as const) {
    const count = Math.floor(seconds / size)
    if (count > 0) parts.push(`${count}${unit}`)
    seconds %= size
  }
  return parts.join(' ') || '0s'
}

export function dispatchShips(
  types: S['FleetIntent4']['ships'][number]['ship_type'][],
  values: Record<string, string>,
  owner: string,
): S['FleetIntent4']['ships'] {
  return types.flatMap((ship_type) => {
    const count = dispatchQuantity(values[ship_type])
    return BigInt(count) > 0n ? [{ owner, ship_type, count }] : []
  })
}
export function dispatchSelection(
  mission: S['FleetIntent4']['mission'],
  coordinates: S['Coordinates'],
  kind: 'Planet' | 'Moon' = 'Planet',
): S['DestinationSelection4'] {
  return mission === 'Harvest'
    ? { type: 'DebrisAt', coordinates }
    : mission === 'Colonize'
      ? { type: 'EmptyPositionAt', coordinates }
      : { type: 'BodyAt', coordinates, kind }
}
export function flightSchedule(
  duration: number,
  departure: number,
  mission: S['FleetIntent4']['mission'],
  holding = 0,
  sharedArrival?: number,
) {
  const earliestArrival = departure + duration
  const arrival = Math.max(earliestArrival, sharedArrival ?? earliestArrival)
  const returnAt =
    mission === 'Deploy'
      ? null
      : arrival + duration + (mission === 'Hold' ? holding : 0)
  return { arrival, returnAt, total: (returnAt ?? arrival) - departure }
}
