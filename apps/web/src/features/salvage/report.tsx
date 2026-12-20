import { Timestamp } from '../../ui/timestamp'
import { useContext } from 'react'
import { ScreenContext } from '../../shell/screen-context'
import { SessionContext } from '../../shell/session-context'
import type { components } from '../../contracts'
import { CoordinateLink } from '../coordinate-link'
import { artifactNames } from './actions'
import { MissionLink } from './log-link'
import styles from './briefing.module.css'

type Outcome = components['schemas']['MissionOutcomePayload4']

function Observation({
  route,
}: {
  route: NonNullable<Outcome['route_observation']>
}) {
  const [first, second] = route.fixes

  return (
    <>
      {!route.completed ? (
        <>
          <strong>Probe recalled from angle {route.angle}</strong>
          <p>
            The probe turned back before it could measure the wormhole. Check
            the mission log for the next open angle.
          </p>
        </>
      ) : !first ? (
        <>
          <strong>Angle {route.angle} was already mapped</strong>
          <p>
            Your probe observed the wormhole at{' '}
            <Timestamp value={route.observed_at} defaultView="local" />. Another
            reading was already on the shared chart when it returned. Only the
            first reading from each angle improves the crossing odds.
          </p>
        </>
      ) : (
        <>
          <strong>
            {second
              ? `You mapped angles ${first} and ${second}`
              : `You mapped angle ${first}`}
          </strong>
          <p>
            Your probe returned with{' '}
            {second ? 'two of the four readings' : 'one of the four readings'}{' '}
            needed to map the wormhole. You added {second ? '5' : '2.5'}{' '}
            percentage points to the finished ark’s chance of crossing.
          </p>
          <p>Open the shared chart to see which angles still need a probe.</p>
        </>
      )}

      {route.tile === 'returned' && (
        <p>Your ceramic tile is back in your inventory.</p>
      )}
      {route.tile === 'used' && (
        <p>You used one ceramic tile to map both angles in one flight.</p>
      )}
    </>
  )
}

export function SalvageReport({
  payload,
  origin,
}: {
  payload: Outcome
  origin?: string
}) {
  const screen = useContext(ScreenContext)
  const session = useContext(SessionContext)
  const universe = screen?.universeName ?? session?.universeName
  const body = screen?.body?.id ?? origin
  const find = payload.salvage
  const route = payload.route_observation
  const returned = payload.kind === 'Returned'
  return (
    <div className={styles.report}>
      <div className={styles.kicker}>
        System 101 · {route ? 'Wormhole survey' : 'Salvage'}
      </div>
      {route && <Observation route={route} />}
      {route && (
        <span className={styles.observed}>
          {route.completed && route.fixes.length > 0 && (
            <>
              Observed at{' '}
              <Timestamp value={route.observed_at} defaultView="local" />·{' '}
            </>
          )}
          Probe returned
          {payload.origin_coordinates && (
            <>
              {' '}
              to{' '}
              <CoordinateLink
                at={payload.origin_coordinates}
                target={payload.origin_kind === 'Moon' ? 'moon' : 'planet'}
                label="origin"
                inline
              />
            </>
          )}
        </span>
      )}
      {find?.buoy && (
        <>
          <strong>You found a Sons claim buoy</strong>
          <p>
            The buoy points to {find.buoy.name}{' '}
            <CoordinateLink
              at={find.buoy.coordinates}
              label="buoy return address"
              inline
            />
            . Open the mission log to plan a scouting flight before you raid.
          </p>
        </>
      )}
      {find?.artifact && (
        <p>
          <strong>{artifactNames[find.artifact]}</strong>{' '}
          {returned
            ? 'delivered to your inventory.'
            : 'aboard your recycler. It enters your inventory when the ship returns.'}{' '}
          {find.artifact === 'tile'
            ? 'Mount it on a survey probe to map two open angles at once.'
            : find.artifact === 'bearing'
              ? 'Use it to locate a loaded Sons supply ship.'
              : 'Keep it for repairs.'}
        </p>
      )}
      {find && !find.artifact && !find.buoy && (
        <p>
          No artifact on this trip. Search a different field for another chance.
        </p>
      )}
      {body && universe && <MissionLink universe={universe} origin={body} />}
    </div>
  )
}
