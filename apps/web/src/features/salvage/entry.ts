import type { GalaxySearch } from '../../shell/galaxy-location'
import type { useOpening } from '../opening/use-opening'

type Opening = Pick<
  ReturnType<typeof useOpening>,
  'loading' | 'open' | 'salvage' | 'failure'
>

export function missionEntry(
  opening: Opening,
  map: GalaxySearch,
  systems: number | undefined,
) {
  // Preserve a real system 101 on larger maps. The seasonal endpoint is
  // virtual and is only available while the outer signal is active.
  const returnMap =
    map.system === 101 && (systems ?? 0) < 101 && !opening.open ? {} : map
  if (opening.salvage) return { mode: 'log', returnMap } as const
  if (opening.failure) return { mode: 'retry', returnMap } as const
  if (opening.loading) return { mode: 'checking', returnMap } as const
  return { mode: 'map', returnMap } as const
}
