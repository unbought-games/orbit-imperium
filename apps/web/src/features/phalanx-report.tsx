import type { components } from '../contracts'
import { CoordinateLink } from './coordinate-link'
import { label } from '../ui/format'
import { NumberValue, ResourceQuantity } from '../ui/number-value'
import { exactTime } from './mission-presentation'
import { Panel } from '../ui/panel'
import styles from './report-observation.module.css'
type S = components['schemas']
type Endpoint = S['PhalanxEndpoint4']
const galaxyKind = {
  Planet: 'planet',
  Moon: 'moon',
  Debris: 'debris',
  EmptyPosition: 'planet',
} as const

function endpoint(e: Endpoint, selectedBody?: string, prefix = '') {
  return (
    <span className={styles.phalanxEndpoint}>
      {prefix}
      {label(e.kind)}{' '}
      <CoordinateLink
        at={e.coordinates}
        origin={selectedBody}
        label={label(e.kind)}
        target={galaxyKind[e.kind]}
        known={e.kind === 'EmptyPosition' ? { empty: true } : undefined}
      />
    </span>
  )
}

function MovementRoute({
  row,
  selectedBody,
}: {
  row: S['PhalanxRow4']
  selectedBody?: string
}) {
  if (row.kind === 'Missile')
    return (
      <p>
        <CoordinateLink
          at={row.source}
          origin={selectedBody}
          label="missile source"
        />{' '}
        → {endpoint(row.target, selectedBody)}
      </p>
    )

  const {
    effective_origin: home,
    effective_destination: away,
    original_origin: origin,
    original_destination: destination,
  } = row.endpoints
  const returning = row.phase === 'Returning'
  // A redirected flight or a return has a distinct original route.
  const showOriginal =
    returning || home.body !== origin.body || away.body !== destination.body
  return (
    <>
      <p>
        {endpoint(returning ? away : home, selectedBody)} →{' '}
        {endpoint(returning ? home : away, selectedBody)}
      </p>
      {showOriginal && (
        <p>
          Original route: {endpoint(origin, selectedBody)} →{' '}
          {endpoint(destination, selectedBody)}
        </p>
      )}
    </>
  )
}

export function PhalanxReport({
  observation,
  origin,
}: {
  origin?: string
  observation: S['PhalanxReport4']
}) {
  const r = observation.report
  const movements = [...r.rows].sort((a, b) => a.deadline.at - b.deadline.at)
  return (
    <Panel
      as="section"
      aria-label="Report observation"
      className={styles.observation}
    >
      <h3>Sensor Phalanx · historical observation</h3>
      <p>
        Observed {exactTime(r.at)}. This saved report does not update when
        reopened or refreshed.
      </p>
      <p>
        {endpoint(r.source, origin, 'From ')} ·{' '}
        {endpoint(r.target, origin, 'Target ')}
      </p>
      <p>
        Paid <ResourceQuantity resource="deuterium" value={r.cost} /> from the
        source moon.
      </p>
      {!r.rows.length && (
        <p>
          No visible movements were observed. Hidden movements are not
          disclosed.
        </p>
      )}
      {movements.map((row, i) => (
        <section key={i}>
          <h4>
            {row.kind === 'Fleet'
              ? `${label(row.mission)} · ${label(row.phase)} · ${row.owner.name}`
              : `Missiles · ${row.attacker.name}`}
          </h4>
          <MovementRoute row={row} selectedBody={origin} />
          <p>
            <strong>
              {row.deadline.kind === 'HoldEnd'
                ? 'Hold ends'
                : row.deadline.kind}
              :
            </strong>{' '}
            {exactTime(row.deadline.at)}
          </p>
          {row.kind === 'Fleet' ? (
            <dl className={styles.grid}>
              {row.ships.map((s) => (
                <div key={s.ship_type}>
                  <dt>{label(s.ship_type)}</dt>
                  <dd>
                    <NumberValue value={s.count} />
                  </dd>
                </div>
              ))}
            </dl>
          ) : (
            <p>
              <NumberValue value={row.count} /> Interplanetary Missiles
            </p>
          )}
        </section>
      ))}
      <p>
        Deadlines and ship counts reflect the observation time. Another
        observation requires an explicit paid scan in Galaxy.
      </p>
    </Panel>
  )
}
