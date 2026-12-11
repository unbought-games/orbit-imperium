import { transientAllianceReadCondition } from '../../client-model/public-alliance'
import { usePublicWarRefresh } from '../../client-model/use-public-war-refresh'
import { useCallback, useEffect, useState } from 'react'
import { useStore } from 'zustand'
import type { Coordinator } from '../../client-model/coordinator'
import { currentServerTime } from '../../client-model/game-projection'
import { LoadingRegion } from '../../ui/loading-region'
import { Button } from '../../ui/button'
import { WarList } from './war-list'
import { WarPartyLink } from './diplomacy'
import { WarError } from './war-error'
import type { AllianceWar } from './war-model'
import styles from './wars.module.css'

type Props = { model: Coordinator; ownAlliance?: string }

export function UniverseWars(props: Props) {
  const [open, setOpen] = useState(false)
  return (
    <details
      className={styles.directory}
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary>Wars in this universe</summary>
      {open && <WarDirectory {...props} />}
    </details>
  )
}
function WarDirectory({ model, ownAlliance }: Props) {
  const [wars, setWars] = useState<readonly AllianceWar[] | null>(null)
  const [failure, setFailure] = useState('')
  const [attempt, setAttempt] = useState(0)
  const refresh = useCallback(() => setAttempt((n) => n + 1), [])
  usePublicWarRefresh(true, refresh)
  const revision = useStore(model.store, (state) => state.view?.viewer_revision)
  const now = useStore(model.store, currentServerTime)
  useEffect(() => {
    let current = true
    setFailure('')
    void model
      .allianceQuery({ type: 'Wars' })
      .then((view) => {
        if (!view) throw new Error('Missing bound alliance response')
        if (current) setWars(view.wars ?? [])
      })
      .catch((error: unknown) => {
        if (!current) return
        const temporary = transientAllianceReadCondition(error)
        if (!temporary) setWars(null)
        setFailure(
          temporary ??
            (error instanceof Error ? error.message : 'Request failed'),
        )
      })
    return () => {
      current = false
    }
  }, [model, attempt, revision])
  return (
    <LoadingRegion
      className={styles.directoryResults}
      loading={!wars && !failure}
      label="Loading alliance wars…"
    >
      {failure && (
        <WarError
          operation="Wars"
          condition={failure}
          message={
            wars
              ? 'The war list couldn’t be refreshed. You’re seeing the last loaded list.'
              : 'The war list couldn’t be loaded. Try again.'
          }
        >
          <Button variant="secondary" size="small" onClick={refresh}>
            Try again
          </Button>
        </WarError>
      )}
      {wars && (
        <WarList
          wars={wars}
          now={now}
          partyLink={(party) => (
            <WarPartyLink party={party} ownAlliance={ownAlliance} />
          )}
          empty="No wars are active or under notice."
        />
      )}
    </LoadingRegion>
  )
}
