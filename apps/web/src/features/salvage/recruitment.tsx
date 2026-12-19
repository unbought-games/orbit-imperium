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
            <Timestamp value={lead.at} defaultView="utc" />. Share a fresh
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

export function Evidence({ story }: { story: Story }) {
  return (
    <Disclosure summary="The story so far">
      <p>
        At System 101, two red lights flash together. They’re the same star,
        seen around opposite edges of a wormhole. Our probes are charting a way
        to send a ship through.
      </p>
      <p>
        Wreckage came out. Nobody knows who built it. The yellow claim buoys are
        human. They belong to {story.name}, an alliance that wants to stop the
        crossing.
      </p>
      <p>
        Their planet is Vigil <CoordinateLink at={story.vigil} inline />.{' '}
        {story.bell ? (
          <>
            Its moon, the Bell{' '}
            <CoordinateLink at={story.vigil} target="moon" inline />, can scan a
            planet and see when ships will get home.
          </>
        ) : (
          'The Bell once watched returning fleets from orbit. The moon is gone.'
        )}
      </p>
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
