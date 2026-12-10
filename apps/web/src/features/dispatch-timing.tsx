import { ResourceQuantity } from '../ui/number-value'
import type { components } from '../contracts'
import { flightDuration, flightSchedule } from '../client-model/dispatch-timing'
import {
  FleetPlanningTimestamp,
  fleetTimeLabels,
} from './fleet-planning-timestamp'
import styles from './missions.module.css'

export function DispatchTiming({
  terms,
  mission,
  now,
  message,
  availableFuel,
  holdingMs = 0,
  sharedArrival,
}: {
  terms?: Pick<components['schemas']['FleetTerms4'], 'duration_ms' | 'fuel'>
  mission: components['schemas']['Mission4']
  now: number
  message?: string
  availableFuel?: string
  sharedArrival?: number
  holdingMs?: number
}) {
  const insufficientFuel =
    terms &&
    availableFuel !== undefined &&
    BigInt(terms.fuel) > BigInt(availableFuel)
  const schedule = terms
    ? flightSchedule(terms.duration_ms, now, mission, holdingMs, sharedArrival)
    : null
  return (
    <section
      className={styles.flightTiming}
      aria-label="Flight timing"
      title="Estimated timing if sent now"
    >
      <dl className={styles.flightEndpoints}>
        <div>
          <dt>{fleetTimeLabels.arrival}</dt>
          <dd>
            {schedule ? (
              <FleetPlanningTimestamp
                event="arrival"
                value={schedule.arrival}
                now={now}
              />
            ) : (
              '—'
            )}
          </dd>
        </div>
        {mission !== 'Deploy' && (
          <div>
            <dt>{fleetTimeLabels.return}</dt>
            <dd>
              {schedule?.returnAt != null ? (
                <FleetPlanningTimestamp
                  event="return"
                  value={schedule.returnAt}
                  now={now}
                />
              ) : (
                '—'
              )}
            </dd>
          </div>
        )}
      </dl>
      <dl className={styles.flightCosts}>
        <div>
          <dt>One-way flight</dt>
          <dd>{terms ? flightDuration(terms.duration_ms) : '—'}</dd>
        </div>
        {mission !== 'Deploy' && (
          <div>
            <dt>{mission === 'Hold' ? 'Total mission' : 'Total flight'}</dt>
            <dd>{schedule ? flightDuration(schedule.total) : '—'}</dd>
          </div>
        )}
        <div>
          <dt>Deuterium consumed</dt>
          <dd className={insufficientFuel ? styles.fieldError : undefined}>
            {terms ? (
              <>
                <ResourceQuantity resource="deuterium" value={terms.fuel} />
                {insufficientFuel && <span> · Insufficient fuel</span>}
              </>
            ) : (
              '—'
            )}
          </dd>
        </div>
      </dl>
      <p>{terms ? '' : (message ?? 'Updating flight times…')}</p>
    </section>
  )
}
