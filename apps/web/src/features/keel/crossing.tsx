import {
  ArrowRight,
  Download,
  ScrollText,
  Telescope,
  Wrench,
  Shield,
  Rocket,
  Radar,
} from 'lucide-react'
import { Disclosure } from '../../ui/disclosure'
import { ButtonLinkAnchor } from '../../ui/button'
import { ResourceValue } from '../../ui/resource-value'
import { formatWholeNumber } from '../../ui/whole-number'
import { Timestamp } from '../../ui/timestamp'
import { Link } from '../../ui/link'
import { routeTarget } from '../../shell/route-target'
import { useGameScreen } from '../../shell/screen-context'
import {
  cargoProgress,
  difference,
  has,
  stationLog,
  type Yard,
  type Ark,
} from './model'
import { Amounts } from './shared'
import styles from './yard.module.css'

export function Hull({ yard }: { yard: Yard }) {
  if (!yard.bill) return null
  return (
    <div className={styles.hull}>
      {cargoProgress(yard).map(
        ({ resource, goal, installed, waiting, needed }) => (
          <div className={styles.material} key={resource}>
            <ResourceValue resource={resource}>{resource}</ResourceValue>
            <span className={styles.rail} aria-hidden>
              <i style={{ width: (100 * installed) / goal + '%' }} />
              <b style={{ width: (100 * waiting) / goal + '%' }} />
            </span>
            <strong>
              {needed
                ? formatWholeNumber(String(needed)) + ' needed'
                : waiting
                  ? 'On dock'
                  : 'Installed'}
            </strong>
          </div>
        ),
      )}
    </div>
  )
}

export function Odds({ ark: a }: { ark: Ark }) {
  return (
    <div className={styles.odds}>
      <span>
        {a.crossed !== undefined ? 'Launch chance' : 'Chance now'}{' '}
        <strong>{a.chance / 100}%</strong>
      </span>
      {!a.complete && a.crossed === undefined && (
        <>
          <ArrowRight size={16} aria-hidden />
          <span>
            If finished <strong>{a.potential / 100}%</strong>
          </span>
        </>
      )}
    </div>
  )
}

export function Terms({ ark: a }: { ark: Ark }) {
  const o = a.odds
  return (
    <Disclosure summary="Crossing chances">
      <div className={styles.ledger}>
        <div>
          An unfinished ark has a {o.emergency}% chance. Fill all three holds to
          start at {o.seaworthy}% and unlock every bonus the fleet has earned.
        </div>
        <div className={styles.bonus}>
          <Telescope size={16} aria-hidden />
          Route mapped · {a.fixes}/4 <strong>+{a.fixes * o.step} points</strong>
        </div>
        <div className={styles.bonus}>
          <Radar size={16} aria-hidden />
          {a.bell ? 'Bell destroyed' : 'Destroy the Bell'}{' '}
          <strong>
            {a.bell ? 'Earned' : 'Available'} · +{o.bell}
          </strong>
        </div>
        <div className={styles.bonus}>
          <Shield size={16} aria-hidden />
          Shields · {a.shields}/4 <strong>+{a.shields * o.step} points</strong>
        </div>
        <div className={styles.bonus}>
          <Rocket size={16} aria-hidden />
          Fuel reserves · {a.tanks}/4{' '}
          <strong>+{a.tanks * o.step} points</strong>
        </div>
        <div>
          {a.bell
            ? 'The Sons lost their scanning moon. Its destruction counts once.'
            : 'Destroy the Sons’ scanning moon above Vigil with Dreadnoughts. Even if your fleet is lost, destroying the Bell earns the bonus.'}
        </div>
        <div>
          Each shield costs <Amounts value={{ crystal: o.shield_cost }} />. Each
          fuel reserve costs <Amounts value={{ deuterium: o.fuel_cost }} />.
          Each adds {o.step} points once installed.
        </div>
        <div>
          Winning a marked defense adds {o.defended} points once
          {a.defended ? ' (earned)' : ''}. Each damaged relay costs{' '}
          {Math.abs(o.relay)} points until repaired. {a.offline} of{' '}
          {o.max_offline} offline.
        </div>
        <div>
          The launch record was sealed{' '}
          <Timestamp value={a.published_at} defaultView="local" />. Save a copy
          to verify the outcome after launch.
        </div>
        <ButtonLinkAnchor
          size="small"
          variant="secondary"
          download="andromeda-launch.json"
          href={
            'data:application/json;charset=utf-8,' +
            encodeURIComponent(JSON.stringify(a, null, 2))
          }
        >
          <Download size={16} aria-hidden />
          Save launch record
        </ButtonLinkAnchor>
      </div>
    </Disclosure>
  )
}

const roles: Record<string, string> = {
  'keel.launch.ark': 'Your Transport left for the ark',
  'keel.launch.battery': 'You sent supplies for the guns',
  'keel.launch.raid': 'Your raiders took off',
  'keel.launch.hold': 'Your guards took off',
  'keel.hold': 'You defended the dock',
  'keel.raid': 'You raided the dock',
}
const events = {
  bell: 'The Bell was destroyed',
  defended: 'The fleet won a marked defense',
  damage: 'A guidance relay went dark',
  repair: 'A guidance relay came back online',
}

export function Cargo({ load: l }: { load: NonNullable<Yard['latest']> }) {
  const stolen = difference(l.accepted, l.used, l.waiting)
  return (
    <>
      {has(l.accepted) && (
        <span>
          Unloaded <Amounts value={l.accepted} />
        </span>
      )}
      {has(l.used) && (
        <span>
          {l.purpose === 'ark' ? 'Installed' : 'Paid for defenses'}{' '}
          <Amounts value={l.used} />
        </span>
      )}
      {has(l.waiting) && (
        <span>
          On dock <Amounts value={l.waiting} />{' '}
          {l.shift && (
            <>
              · Guard until <Timestamp value={l.shift} defaultView="local" />
            </>
          )}
        </span>
      )}
      {has(l.returned) && (
        <span>
          Returned <Amounts value={l.returned} />
        </span>
      )}
      {has(stolen) && (
        <span>
          Stolen <Amounts value={stolen} />
        </span>
      )}
    </>
  )
}

export function Latest({ yard: y }: { yard: Yard }) {
  const { universeName, body } = useGameScreen()
  const l = y.latest
  if (!body || !l) return null
  return (
    <div className={styles.line}>
      <Link {...routeTarget(universeName, 'reports', body.id, l.report)}>
        Your last delivery
      </Link>
      {l.used.crystal && y.shifts?.some((s) => s.lights && s.at === l.shift)
        ? 'Your crystal lit the habitat decks.'
        : null}
      {has(l.used) ? (
        <span>
          {l.purpose === 'ark' ? 'Installed' : 'Paid for defenses'}{' '}
          <Amounts value={l.used} />
        </span>
      ) : null}
    </div>
  )
}

export function History({ yard: y }: { yard: Yard }) {
  const { universeName, body } = useGameScreen()
  if (!body) return null
  const rows = stationLog(y)
  if (!rows.length) return null
  const route = (report: string) =>
    routeTarget(universeName, 'reports', body.id, report)
  return (
    <Disclosure summary="Station log & your flights">
      <ol className={styles.timeline}>
        {rows.map((entry, i) => {
          const Icon =
            entry.type === 'flight'
              ? Rocket
              : entry.type === 'load'
                ? ScrollText
                : Wrench
          return (
            <li key={entry.at + '-' + entry.type + '-' + i}>
              <Icon size={16} aria-hidden />
              <div>
                {entry.type === 'load' ? (
                  <>
                    <Link {...route(entry.load.report)}>
                      {entry.load.purpose === 'ark'
                        ? 'Your ark delivery'
                        : 'Your defense supplies'}
                    </Link>
                    <span>
                      Delivered{' '}
                      <Timestamp value={entry.at} defaultView="local" />
                    </span>
                    <Cargo load={entry.load} />
                  </>
                ) : entry.type === 'shift' ? (
                  <>
                    <strong>Crew shift</strong>
                    <span>
                      Installed <Amounts value={entry.shift.installed} />
                    </span>
                    {entry.shift.lights ? 'The habitat lights came on.' : null}
                  </>
                ) : entry.type === 'event' ? (
                  <strong>{events[entry.event.kind]}</strong>
                ) : entry.flight.report ? (
                  <Link {...route(entry.flight.report)}>
                    {roles[entry.flight.role]}
                  </Link>
                ) : (
                  <strong>{roles[entry.flight.role]}</strong>
                )}
              </div>
              {entry.type !== 'load' && (
                <Timestamp
                  value={entry.at}
                  variant="subtle"
                  defaultView="local"
                />
              )}
            </li>
          )
        })}
      </ol>
    </Disclosure>
  )
}
