import { ArrowUpRight } from 'lucide-react'
import styles from './reports.module.css'

export function ReportFleetBadge({ id }: { id: string }) {
  return (
    <span id={id} className={styles.fleetEnRoute}>
      <ArrowUpRight size={16} aria-hidden="true" /> Fleet en route
    </span>
  )
}
