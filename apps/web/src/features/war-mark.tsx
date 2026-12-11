import { useContext } from 'react'
import { useStore } from 'zustand'
import type { components } from '../contracts'
import { currentServerTime } from '../client-model/game-projection'
import type { Coordinator } from '../client-model/coordinator'
import { SessionContext } from '../shell/session-context'
import { useTimestampClock } from '../ui/use-timestamp-clock'
import styles from './player-name.module.css'

type WarWindow = components['schemas']['WarWindow']
const active = (war: WarWindow, now: number) =>
  war.starts_at <= now && now < war.ends_at

function BoundWarMark({ war, model }: { war: WarWindow; model: Coordinator }) {
  return useStore(model.store, (state) =>
    active(war, currentServerTime(state)),
  ) ? (
    <Mark />
  ) : null
}
function PublicWarMark({ war }: { war: WarWindow }) {
  return active(war, useTimestampClock()) ? <Mark /> : null
}
function Mark() {
  return (
    <span className={styles.atWar} title="Your alliances are at war">
      At war
    </span>
  )
}
export function WarMark({ war }: { war: WarWindow }) {
  const session = useContext(SessionContext)
  return session ? (
    <BoundWarMark war={war} model={session.model} />
  ) : (
    <PublicWarMark war={war} />
  )
}
