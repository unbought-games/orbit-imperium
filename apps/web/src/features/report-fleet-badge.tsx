import { ArrowUpRight } from 'lucide-react'
import { routeTarget } from '../shell/route-target'
import { useGameScreen } from '../shell/screen-context'
import { Link } from '../ui/link'
import styles from './reports.module.css'

export function ReportFleetBadge({ id }: { id: string }) {
  const { universeName, body } = useGameScreen()
  if (!body) return null
  return (
    <Link
      {...routeTarget(universeName, 'fleets', body.id)}
      className={styles.fleetEnRoute}
      aria-label="Fleet en route · Open Fleets"
    >
      <span id={id}>
        <ArrowUpRight size={16} aria-hidden="true" /> Fleet en route
      </span>
    </Link>
  )
}
