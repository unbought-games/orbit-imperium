import { ArrowRight } from 'lucide-react'
import { Link } from '../../ui/link'
import { galaxyTarget, type GalaxySearch } from '../../shell/galaxy-location'
import styles from './briefing.module.css'

export const missionHash = 'salvage-log'

export function MissionLink({
  universe,
  origin,
  map,
  compact,
}: {
  universe: string
  origin: string
  map?: GalaxySearch
  compact?: boolean
}) {
  return (
    <Link
      {...galaxyTarget(universe, origin, map ?? {})}
      hash={missionHash}
      className={map ? styles.banner : styles.logLink}
    >
      {map && (
        <span>
          <strong>System 101 · Wormhole expedition</strong>
          <span>Recover wreckage, track the Sons and map the crossing.</span>
        </span>
      )}
      <span>
        {compact ? 'Mission log' : 'Open mission log'}{' '}
        <ArrowRight size={16} aria-hidden />
      </span>
    </Link>
  )
}
