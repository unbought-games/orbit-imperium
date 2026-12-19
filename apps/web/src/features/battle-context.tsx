import { useGameScreen } from '../shell/screen-context'
import { coordinates } from '../ui/format'
import type { Battle, battleSimulation } from './battle-simulation'
import { bodyIdentityLabel } from './body-identity-label'
import { reportAge } from './report-preview'
import styles from './combat-simulation.module.css'

export function BattleContext({
  battle,
  report,
  now,
  hasAllies,
}: {
  battle: ReturnType<typeof battleSimulation>
  report: Battle
  now: number
  hasAllies: boolean
}) {
  const { body } = useGameScreen()
  const origin = battle.attacking ? body : battle.origin
  return (
    <section aria-label="Battle snapshot" className={styles.battle}>
      <div>
        <span>{battle.attacking ? 'Selected origin' : 'Attacker origin'}</span>
        <strong>
          {origin ? (
            <>
              {bodyIdentityLabel(origin.name, origin.kind)}{' '}
              {coordinates(origin)}
            </>
          ) : (
            'Unknown'
          )}
        </strong>
      </div>
      <div>
        <span>Target{!battle.targetKind && ' · type unknown'}</span>
        <strong>
          {bodyIdentityLabel(battle.targetName, battle.targetKind)}{' '}
          {coordinates({ coordinates: report.target })}
        </strong>
      </div>
      <p>
        Combat report ·{' '}
        <time
          dateTime={new Date(report.at).toISOString()}
          title={new Date(report.at).toLocaleString()}
        >
          {reportAge(report.at, now)}
        </time>
        . Start counts include survivors and reported repairs. Forces may have
        changed.
        {hasAllies &&
          ' Check allied fleets below. Remaining counts combine all fleets on each side.'}
      </p>
    </section>
  )
}
