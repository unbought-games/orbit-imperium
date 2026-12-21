import { Check, Clock3, RadioTower, Rocket } from 'lucide-react'
import { useCountdown } from '../../client-model/use-clock'
import { routeTarget } from '../../shell/route-target'
import { Button } from '../../ui/button'
import { Link } from '../../ui/link'
import { Heading } from '../../ui/typography'
import { SupporterIdentity } from '../supporter-identity'
import type { Briefing } from './actions'
import type { surveyChart } from './survey'
import styles from './briefing.module.css'

type Chart = ReturnType<typeof surveyChart>

function Rotation({ remaining }: { remaining: number }) {
  const countdown = useCountdown(0, 'compact')
  return <span>{countdown(remaining)}</span>
}

export function RouteChart({
  chart,
  data,
  busy,
  blocker,
  launch,
  universe,
  origin,
}: {
  chart: Chart
  data: Briefing
  busy: boolean
  blocker: string | null
  launch: (angle: number) => void
  universe: string
  origin: string
}) {
  const { angles, recorded, ready, next, current, inFlight } = chart
  const mounted = data.artifacts.some((a) => a.mounted)
  return (
    <section
      id="survey-chart"
      tabIndex={-1}
      className={styles.survey}
      aria-label="Shared wormhole survey"
    >
      <div className={styles.scene}>
        <div className={styles.kicker}>
          <RadioTower size={16} aria-hidden /> Shared mission
        </div>
        <Heading level={3}>Map the crossing</Heading>
      </div>
      <div className={styles.body}>
        <p>
          Probes measure the wormhole from four directions. Each new angle adds
          2.5 percentage points to{' '}
          {data.keel?.ark
            ? 'the finished ark’s chance of crossing.'
            : 'every captain’s chance of crossing.'}
        </p>
        <strong className={styles.progress}>
          {recorded} of 4 angles mapped
        </strong>
        <ol className={styles.track} aria-label="Survey angles">
          {angles.map(({ angle, fix, open, flight }) => (
            <li
              key={angle}
              data-state={
                fix ? 'mapped' : flight ? 'flying' : open ? 'open' : 'waiting'
              }
            >
              <span className={styles.node}>
                {fix ? (
                  <Check size={16} aria-label="Mapped" />
                ) : flight ? (
                  <Rocket size={16} aria-label="In flight" />
                ) : open ? (
                  angle
                ) : (
                  <Clock3 size={16} aria-label="Waiting" />
                )}
              </span>
              <strong>Angle {angle}</strong>
              <span>
                {fix ? (
                  <SupporterIdentity name={fix.yours ? 'You' : fix.player} />
                ) : flight ? (
                  'In flight'
                ) : open ? (
                  'Open'
                ) : (
                  'Next'
                )}
              </span>
            </li>
          ))}
        </ol>
        {recorded === 4 ? (
          <div className={styles.success}>
            <Check size={16} aria-hidden /> Chart complete · +10 percentage
            points
          </div>
        ) : ready.length > 0 ? (
          <>
            <p>
              {mounted && current.length === 2
                ? 'Your tile can map both angles with one probe. Launching costs fuel and uses a fleet slot.'
                : 'Each launch uses one probe, fuel and a fleet slot. The angle counts when the probe returns.'}
            </p>
            <div className={styles.actions}>
              {ready.map(({ angle }) => (
                <Button
                  key={angle}
                  variant="secondary"
                  size="small"
                  disabled={busy || !!blocker}
                  onClick={() => launch(angle)}
                >
                  <Rocket size={16} aria-hidden /> Launch to angle {angle}
                </Button>
              ))}
            </div>
            {blocker && <p>{blocker}</p>}
          </>
        ) : current.length === 0 && next.length > 0 ? (
          <div className={styles.waiting}>
            <Clock3 size={16} aria-hidden />
            <div>
              <strong>
                {next.length === 1
                  ? `Angle ${next[0].angle} opens`
                  : `Angles ${next[0].angle} and ${next[1].angle} open`}{' '}
                in{' '}
                <Rotation
                  key={data.window_remaining_ms}
                  remaining={data.window_remaining_ms}
                />
              </strong>
              <p>
                Angles rotate every 30 minutes. Send a probe when yours opens.
                The first to return gets credit.
              </p>
            </div>
          </div>
        ) : null}
        {recorded === 4 && (
          <p>
            No more survey probes needed.{' '}
            {data.recruitment?.membership === 'sons'
              ? 'Guard the depots or watch Keel Station.'
              : 'Recover supplies for the ark or guard the dock.'}
          </p>
        )}
        {inFlight.length > 0 && (
          <div role="status" className={styles.tracking}>
            {inFlight.map(({ angle, flight }) => (
              <span key={angle}>
                Angle {angle} probe{' '}
                {flight === 'Launching'
                  ? 'awaiting confirmation'
                  : flight === 'Returning'
                    ? 'returning'
                    : 'outbound'}
              </span>
            ))}
            <Link {...routeTarget(universe, 'fleets', origin)}>
              Track in Fleets
            </Link>
          </div>
        )}
      </div>
    </section>
  )
}
