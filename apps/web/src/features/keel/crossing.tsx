import { Disclosure } from '../../ui/disclosure'
import { Link } from '../../ui/link'
import { routeTarget } from '../../shell/route-target'
import { useGameScreen } from '../../shell/screen-context'
import { cutoff, difference, has, utc, type Yard, type Ark } from './model'
import { Amounts } from './shared'
import styles from './yard.module.css'

export function Terms({ ark: a }: { ark: Ark }) {
  const o = a.odds
  return (
    <Disclosure summary="Crossing odds & draw">
      <div className={styles.ledger}>
        <div>
          Skeleton crew · {o.emergency}% flat if any hold falls short. A
          finished hull starts at {o.seaworthy}%.
        </div>
        <div>
          Route · {a.fixes}/4 chart fixes · +{a.fixes * o.step} points
        </div>
        <div>
          Shield · {a.shields}/4 banks · +{a.shields * o.step} points
        </div>
        <div>
          Fuel · {a.tanks}/4 reserves · +{a.tanks * o.step} points
        </div>
        <div>
          Each fix or full bank adds {o.step} points. After the hull’s share,
          each shield needs <Amounts value={{ crystal: o.shield_cost }} /> and
          each reserve needs <Amounts value={{ deuterium: o.fuel_cost }} />.
          Only installed supplies count.
        </div>
        <div>
          Win a designated staging or yard defense · +{o.defended} once{' '}
          {a.defended ? '· earned' : ''}
        </div>
        <div>
          Destroy the Bell, the Sons’ scanning moon · +{o.bell}{' '}
          {a.bell ? '· earned' : ''}
        </div>
        <div>
          Guidance · {a.offline}/3 relays offline · {o.relay} each until
          repaired
        </div>
        {a.events.map((e, i) => (
          <div key={i}>
            {utc(e.at)} ·{' '}
            {
              {
                bell: 'Bell destroyed',
                defended: 'Designated raid stopped',
                damage: 'Relay disabled',
                repair: 'Relay restored',
              }[e.kind]
            }
          </div>
        ))}
        <Disclosure
          summary={'Check the draw · posted ' + utc(a.published_at, true)}
        >
          <div className={styles.ledger}>
            <strong>SHA-256 commitment</strong>
            <code>{a.commitment}</code>
            <strong>Exact prefix</strong>
            <code>{a.prefix}</code>
            <span>
              Save both before launch. Append the revealed text to the prefix,
              including its last |. Hash as UTF-8 without a newline. The
              lowercase SHA-256 hex must match.
            </span>
            <span>
              Hash <code>roll|</code> followed by the same reveal. Read the
              first eight hex digits as an unsigned integer. Multiply by 10,000,
              divide by 4,294,967,296 and round down. A roll below {a.chance} at
              today’s odds succeeds.
            </span>
            {a.reveal && (
              <>
                <strong>Reveal</strong>
                <code>{a.reveal}</code>
                <span>
                  Roll {a.roll} · {a.crossed ? 'Crossed' : 'Crossing failed'}
                </span>
              </>
            )}
          </div>
        </Disclosure>
      </div>
    </Disclosure>
  )
}

const roles: Record<string, string> = {
  'keel.launch.ark': 'Ark cargo launched',
  'keel.launch.battery': 'Battery supplies launched',
  'keel.launch.raid': 'Raid launched',
  'keel.launch.hold': 'Guard fleet launched',
  'keel.hold': 'Fought on guard',
  'keel.raid': 'Fought in raid',
}
export function Latest({ yard: y }: { yard: Yard }) {
  const { universeName, body } = useGameScreen()
  if (!body) return null
  const route = (report: string) =>
    routeTarget(universeName, 'reports', body.id, report)
  const latest = y.latest
  return (
    <>
      {latest && (
        <div className={styles.line}>
          <Link {...route(latest.report)}>Your dock receipt</Link>
          {latest.used.crystal &&
          y.shifts?.some((s) => s.lights && s.at === latest.shift)
            ? 'Your crystal went in when the lights came on.'
            : null}
          {has(latest.used) && (
            <span>
              {latest.purpose === 'ark' ? 'Installed' : 'Spent on defenses'}{' '}
              <Amounts value={latest.used} />
            </span>
          )}
          {has(latest.waiting) && (
            <span>
              On dock <Amounts value={latest.waiting} />{' '}
              {latest.shift &&
                latest.shift !== y.next_shift &&
                '· Guard until ' + utc(latest.shift)}
            </span>
          )}
          {has(latest.returned) && (
            <span>
              {latest.at > cutoff
                ? 'Missed the last dock · Returned'
                : 'Excess returned'}{' '}
              <Amounts value={latest.returned} />
            </span>
          )}
          {has(difference(latest.accepted, latest.used, latest.waiting)) && (
            <span>
              Stolen{' '}
              <Amounts
                value={difference(latest.accepted, latest.used, latest.waiting)}
              />
            </span>
          )}
        </div>
      )}
    </>
  )
}

export function History({ yard: y }: { yard: Yard }) {
  const { universeName, body } = useGameScreen()
  if (!body) return null
  const route = (report: string) =>
    routeTarget(universeName, 'reports', body.id, report)
  return (
    <>
      {!!(y.history?.length || y.watch?.length || y.shifts?.length) && (
        <Disclosure summary="Your flights & yard shifts">
          <div className={styles.ledger}>
            {y.watch?.map((w, i) => (
              <div key={i}>
                {utc(w.at, true)} ·{' '}
                {w.report ? (
                  <Link {...route(w.report)}>{roles[w.role]}</Link>
                ) : (
                  roles[w.role]
                )}
              </div>
            ))}
            {y.history?.map((l) => (
              <div key={l.report}>
                <Link {...route(l.report)}>
                  {utc(l.at, true)} · {l.purpose === 'ark' ? 'Ark' : 'Defenses'}
                </Link>
                <div>
                  Unloaded <Amounts value={l.accepted} />
                  {has(l.used) && (
                    <>
                      {' · '}
                      {l.purpose === 'ark' ? 'Installed' : 'Paid'}{' '}
                      <Amounts value={l.used} />
                    </>
                  )}
                </div>
                {has(l.returned) && (
                  <div>
                    Returned <Amounts value={l.returned} />
                  </div>
                )}
                {has(l.waiting) && (
                  <div>
                    On dock <Amounts value={l.waiting} />
                  </div>
                )}
                {has(difference(l.accepted, l.used, l.waiting)) && (
                  <div>
                    Stolen{' '}
                    <Amounts
                      value={difference(l.accepted, l.used, l.waiting)}
                    />
                  </div>
                )}
              </div>
            ))}
            {y.shifts?.map((s) => (
              <div key={s.at}>
                {utc(s.at)} · Crew installed <Amounts value={s.installed} />
                {s.lights ? ' · Windows lit' : ''}
              </div>
            ))}
          </div>
        </Disclosure>
      )}
    </>
  )
}
