import type { ReactNode } from 'react'
import { useTimestampClock } from '../../ui/use-timestamp-clock'
import { enlistment } from './recruitment-model'
import { routeTarget } from '../../shell/route-target'
import { useGameScreen } from '../../shell/screen-context'
import { Button, ButtonLink } from '../../ui/button'
import { Disclosure } from '../../ui/disclosure'
import { Link } from '../../ui/link'
import { Timestamp } from '../../ui/timestamp'
import { CoordinateLink } from '../coordinate-link'
import { PlayerName } from '../player-name'
import { MissionScene } from './mission-story'
import type { Action, Briefing } from './actions'
import styles from './briefing.module.css'

type Story = NonNullable<Briefing['recruitment']>

function PrivateOrders({ story, busy }: { story: Story; busy: boolean }) {
  const { prepareDispatch } = useGameScreen()
  const now = useTimestampClock()
  const orders = story.orders
  if (!orders)
    return <p>There are no new orders. Check your flights or catch up below.</p>
  const { station, lead } = orders
  return (
    <>
      <p>
        You fly for the Sons. Bring deuterium to Vigil{' '}
        <CoordinateLink at={story.vigil} inline /> so the patrol can launch. One
        Small Cargo can help.
      </p>
      <div className={styles.actions}>
        <Button
          disabled={busy}
          size="small"
          onClick={() =>
            prepareDispatch({
              coordinates: story.vigil,
              mission: 'Transport',
              targetKind: 'planet',
            })
          }
        >
          Plan fuel transport
        </Button>
      </div>
      {station && (
        <>
          <p>
            Guard the fuel at {station.name}{' '}
            <CoordinateLink at={station.coordinates} inline />.
          </p>
          <div className={styles.actions}>
            <Button
              variant="secondary"
              size="small"
              disabled={busy}
              onClick={() =>
                prepareDispatch({
                  coordinates: station.coordinates,
                  mission: 'Hold',
                  holdHours: 2,
                  targetKind: 'planet',
                })
              }
            >
              Plan a 2-hour Hold
            </Button>
          </div>
        </>
      )}
      {lead && lead.at > now && (
        <>
          <p>
            The Bell saw {lead.ships} {lead.ships === 1 ? 'ship' : 'ships'} due
            back at <CoordinateLink at={lead.coordinates} inline /> at{' '}
            <Timestamp value={lead.at} defaultView="local" />. Share a fresh
            report with your alliance before it strikes.
          </p>
          <div className={styles.actions}>
            <Button
              variant="secondary"
              size="small"
              disabled={busy}
              onClick={() =>
                prepareDispatch({
                  coordinates: lead.coordinates,
                  mission: 'Espionage',
                  targetKind: 'planet',
                })
              }
            >
              Plan a scouting flight
            </Button>
          </div>
        </>
      )}
    </>
  )
}

export function Evidence({ data }: { data: Briefing }) {
  const story = data.recruitment
  if (!story) return null
  const vote = data.referendum
  return (
    <Disclosure summary="The story so far">
      <ol className={styles.chronicle}>
        <li>
          <strong>Two lights, one star</strong>
          <p>
            Probes saw the same red pulse on both sides of System 101. A
            wormhole was bending the light. Then the wreckage came through.
          </p>
        </li>
        <li>
          <strong>The yellow buoys</strong>
          <p>
            The Sons of the Last Sun claimed the wrecks. They fear a ship
            crossing the wormhole could lead an enemy back to Andromeda.
          </p>
        </li>
        <li>
          <strong>Eyes over Vigil</strong>
          <p>
            {story.bell ? (
              <>
                The Bell, their moon above Vigil{' '}
                <CoordinateLink at={story.vigil} target="moon" inline />, can
                spot fleets on their way home.
              </>
            ) : (
              <>The Bell is gone. The Sons can still scout with probes.</>
            )}
          </p>
        </li>
        <li>
          <strong>
            {data.fixes.length === 4 ? 'A route through' : 'The survey'}
          </strong>
          <p>
            Captains mapped {data.fixes.length} of 4 angles. Each one gives a
            finished ark another 2.5 percentage points.
          </p>
        </li>
        {vote && vote.phase !== 'mandate' && (
          <li>
            <strong>
              {vote.council > vote.independent
                ? 'The Council takes command'
                : 'Captains choose their own ships'}
            </strong>
            <p>
              The first vote ended with {vote.council} for Council and{' '}
              {vote.independent} for independent command.{' '}
              {vote.phase === 'resolution'
                ? 'The fleet is voting on cargo ships or escorts.'
                : vote.phase === 'release'
                  ? 'The shipyard is issuing the winning fleet.'
                  : 'Each captain can choose cargo ships or escorts.'}
            </p>
          </li>
        )}
        {data.keel && (
          <li>
            <strong>Keel Station</strong>
            <p>
              Civilian crews are building one ark for the survivors. Each shift
              moves cargo out of reach of raiders and into the ship.
            </p>
          </li>
        )}
      </ol>
    </Disclosure>
  )
}

export function Recruitment({
  data,
  universe,
  origin,
  busy,
  act,
  showChart,
  declining,
  declineProblem,
}: {
  declining: boolean
  declineProblem: ReactNode
  showChart: () => void
  data: Briefing
  universe: string
  origin: string
  busy: boolean
  act: (action: Action) => void
}) {
  const story = data.recruitment
  if (!story) return null
  const { member, declined, invited, title } = enlistment(story)
  const address = data.buoy ?? story.address
  const alliance = {
    ...routeTarget(universe, 'alliance-discover', origin),
    search: { alliance: story.alliance },
  }
  return (
    <MissionScene
      priority={30}
      art="sensor-phalanx"
      title={title}
      summary={
        member
          ? 'Support the Sons at Vigil'
          : invited
            ? 'Review the Sons’ invitation'
            : declined
              ? 'Send a survey probe'
              : 'Find the Sons’ station'
      }
    >
      <div className={styles.recruitment}>
        {member ? (
          <PrivateOrders story={story} busy={busy} />
        ) : (
          <>
            {invited ? (
              <p>
                {story.invitation === 'salvage'
                  ? 'After your salvage run'
                  : 'After your battle with the Sons'}
                , the recruiter wrote, “If we can follow the wreckage back to
                them, what makes you think they can’t follow us?”
              </p>
            ) : (
              <p>
                {address ? (
                  <>
                    A yellow buoy on the wreckage bears a human address.{' '}
                    <strong>{address.name}</strong>{' '}
                    <CoordinateLink at={address.coordinates} inline /> belongs
                    to {story.name}.
                  </>
                ) : (
                  <>
                    The human alliance {story.name} claims the wreckage from
                    System 101.
                  </>
                )}
              </p>
            )}
            <p>
              {invited
                ? 'Join the Sons of the Last Sun and you’ll fight other human empires to stop the crossing. You can leave at any time.'
                : 'The Sons fear a ship crossing the wormhole could give away our location. They want to stop the crossing.'}
            </p>
            {declined && (
              <p role="status">
                Invitation declined. Your alliance status hasn’t changed.
              </p>
            )}
            {story.membership === 'other' && !declined && (
              <p>
                You already have an alliance. To change sides, leave it first in
                Membership.
              </p>
            )}
            {declineProblem ?? (
              <div className={styles.actions}>
                {declined && (
                  <Button size="small" onClick={showChart}>
                    View route chart
                  </Button>
                )}
                <ButtonLink
                  size="small"
                  variant={declined ? 'secondary' : 'primary'}
                  {...alliance}
                >
                  Inspect alliance [{story.tag}]
                </ButtonLink>
                {invited && (
                  <Button
                    disabled={busy}
                    size="small"
                    variant="secondary"
                    onClick={() => act({ type: 'DeclineInvitation' })}
                  >
                    <span
                      className={styles.decisionLabel}
                      data-label="Decline invitation"
                    >
                      <span>
                        {declining ? 'Declining…' : 'Decline invitation'}
                      </span>
                    </span>
                  </Button>
                )}
                {story.report && (
                  <Link
                    {...routeTarget(universe, 'reports', origin, story.report)}
                  >
                    View your report
                  </Link>
                )}
              </div>
            )}
          </>
        )}
        {story.membership !== 'none' && !declined && (
          <Link
            {...routeTarget(
              universe,
              'alliance',
              origin,
              'settings/membership',
            )}
          >
            Manage membership
          </Link>
        )}
        {story.service && (
          <p>
            {story.service.role === 'recruitment.fuel'
              ? 'Your fuel reached the Sons.'
              : 'Your guard reached its post.'}{' '}
            You were{' '}
            {story.service.side === 'sons' ? 'with the Sons' : 'independent'} at
            arrival.
          </p>
        )}
        {story.accessions.length > 0 && (
          <p>
            {story.accessions.map((pilot, index) => (
              <span key={pilot.id}>
                {index > 0 ? ' and ' : ''}
                <PlayerName player={pilot.id} fallback={pilot.name} />
              </span>
            ))}{' '}
            joined [{story.tag}].
          </p>
        )}
      </div>
    </MissionScene>
  )
}
