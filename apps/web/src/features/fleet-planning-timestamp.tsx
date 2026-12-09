import { atom, useAtom } from 'jotai'
import { useCallback, useRef } from 'react'
import { Timestamp, type TimestampView } from '../ui/timestamp'
import styles from './missions.module.css'

export const fleetTimeLabels = {
  arrival: 'Estimated arrival',
  return: 'Estimated return',
} as const

const planningTimeView = atom<TimestampView>('local')

export function FleetPlanningTimestamp({
  event,
  value,
  now,
}: {
  event: keyof typeof fleetTimeLabels
  value: number
  now: number
}) {
  const [view, setView] = useAtom(planningTimeView)
  const dialog = useRef<HTMLDialogElement>(null)
  const attachTrigger = useCallback((element: HTMLElement | null) => {
    dialog.current = element?.closest('dialog') ?? null
  }, [])
  return (
    <Timestamp
      value={value}
      now={now}
      view={view}
      onViewChange={setView}
      className={styles.planningTimestamp}
      triggerProps={{
        ref: attachTrigger,
        type: 'button',
        title: `Change ${event} time display`,
      }}
      contentProps={{
        'aria-label': fleetTimeLabels[event],
        portalProps: { container: dialog },
      }}
    />
  )
}
