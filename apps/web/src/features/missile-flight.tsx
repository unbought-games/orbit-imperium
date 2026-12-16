import { useRowLink } from '../ui/use-row-link'
import { Link } from '../ui/link'
import { useUniverseName } from '../shell/session-context'
import { routeTarget } from '../shell/route-target'
import rowLinkStyles from '../ui/row-link.module.css'
import type { components } from '../contracts'
import { Heading } from '../ui/typography'
import { NumberValue } from '../ui/number-value'
import { exactTime } from './mission-presentation'
import { PlayerName } from './player-name'
import { FleetFlightRoute } from './fleet-flight-route'
import { missileRoute } from './command-hud/fleet-summary'
import styles from './mission-fleets.module.css'

type S = components['schemas']
export function MissileFlight({
  flight,
  view,
  now,
  origin,
  detail = false,
  as: Container = 'article',
  linkEnabled = true,
}: {
  flight: S['MissileFlightView4']
  view: S['BoundView4']
  now: number
  origin?: string
  detail?: boolean
  as?: 'article' | 'li'
  linkEnabled?: boolean
}) {
  const outgoing = flight.outgoing
  const universeName = useUniverseName()
  const canOpen = outgoing && !detail && !!origin && linkEnabled
  const { linkRef, rowProps } = useRowLink(canOpen)
  return (
    <Container
      {...rowProps}
      aria-label={
        outgoing ? 'Outgoing missile attack' : 'Incoming missile attack'
      }
      data-flight-tone={outgoing ? 'attack' : 'enemy'}
      className={`${styles.card} ${rowLinkStyles.row}`}
    >
      <header className={styles.heading}>
        <Heading level={3} className={styles.title}>
          {canOpen ? (
            <Link
              ref={linkRef}
              className={rowLinkStyles.link}
              aria-label="View missile attack details"
              {...routeTarget(universeName, 'fleets', origin, flight.id)}
            >
              Missile attack
            </Link>
          ) : (
            'Missile attack'
          )}{' '}
          <span>{outgoing ? 'Outbound' : 'Incoming · Hostile'}</span>
        </Heading>
        <span className={styles.missileCount}>
          <NumberValue value={flight.count} />{' '}
          {flight.count === '1'
            ? 'Interplanetary Missile'
            : 'Interplanetary Missiles'}
        </span>
      </header>
      <div className={styles.flight}>
        <FleetFlightRoute
          row={missileRoute(view, flight)}
          now={now}
          origin={origin}
        />
      </div>
      <div className={styles.missileFacts}>
        {outgoing ? (
          <span>Cannot be recalled.</span>
        ) : (
          <span>
            From{' '}
            <PlayerName player={flight.attacker} names={view.player_names} />
          </span>
        )}
        <span>
          Impact{' '}
          <time dateTime={new Date(flight.arrival_at).toISOString()}>
            {exactTime(flight.arrival_at)}
          </time>
        </span>
      </div>
    </Container>
  )
}
