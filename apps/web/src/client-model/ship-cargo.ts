import type { components } from '../contracts'

type S = components['schemas']
type Research = S['BoundView4']['research']

/** Whole units per ship. The profile supplies the rate for this universe. */
export function shipCargo(
  propulsion: S['ShipPropulsionStatistics3'] | null | undefined,
  research: Research,
  base = propulsion?.cargo_capacity,
) {
  if (base === undefined || !propulsion) return undefined
  const percent = propulsion.cargo_percent_per_level
  if (!percent || base === '0') return base
  const level = research.find(
    (r) => r.research === 'HyperspaceTechnology',
  )?.level
  if (level === undefined) return undefined
  return String(
    (BigInt(base) * (100n + BigInt(percent) * BigInt(level))) / 100n,
  )
}
