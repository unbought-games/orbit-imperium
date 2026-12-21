import { sighting, timing } from './sighting'
import { ArrowRight } from 'lucide-react'
import { coordinates as address } from '../../ui/format'
import { Timestamp } from '../../ui/timestamp'
import { useTimestampClock } from '../../ui/use-timestamp-clock'
import { routeTarget } from '../../shell/route-target'
import { Link } from '../../ui/link'
import { CoordinateLink } from '../coordinate-link'
import { MissionScene } from '../salvage/mission-story'
import type { Briefing } from '../salvage/actions'
import styles from './warfare.module.css'

type Scene = NonNullable<Briefing['warfare']>
type Props = { data: Briefing; universe: string; origin: string }

function Incoming({
  threat,
  universe,
}: {
  threat: NonNullable<Scene['threat']>
  universe: string
}) {
  return (
    <MissionScene
      priority={100}
      title="The Sons are coming"
      art="battleship"
      summary={address({ coordinates: threat.target }) + ' · Impact'}
      when={threat.impact}
    >
      <p>
        {threat.homecoming ? (
          <>
            {sighting(threat.ships, threat.ship)}{' '}
            <Timestamp value={threat.homecoming} />.
          </>
        ) : (
          <>A Sons probe scouted your planet.</>
        )}{' '}
        Their raid reaches <CoordinateLink at={threat.target} inline />{' '}
        <strong>
          <Timestamp value={threat.impact} variant="chip" />
        </strong>
        .
      </p>
      <p>
        Ask a friend to send a Hold before impact. Move any ships and cargo
        already at home.
      </p>
      <Link
        className={styles.action}
        {...routeTarget(universe, 'overview', threat.body)}
        hash="fleet-movements"
      >
        View movements <ArrowRight size={16} aria-hidden />
      </Link>
    </MissionScene>
  )
}

function Aftermath({
  last,
  scene,
  origin,
  universe,
}: {
  last: NonNullable<Scene['last']>
  scene: Scene
  origin: string
  universe: string
}) {
  const won = last.outcome === 'DefenderVictory'
  return (
    <MissionScene
      priority={40}
      art="battleship"
      title={
        won
          ? 'You held the line'
          : last.outcome === 'AttackerVictory'
            ? 'The Sons broke through'
            : 'The raid is over'
      }
    >
      <p>
        {last.homecoming ? (
          <>
            {sighting(last.ships, last.ship)}{' '}
            <Timestamp value={last.homecoming} defaultView="local" />.
            {timing(last.impact, last.homecoming)}
          </>
        ) : (
          <>A probe led the Sons to your planet.</>
        )}{' '}
        {last.lost ? (
          <>
            You lost {last.lost} {last.lost === 1 ? 'unit' : 'units'}.
          </>
        ) : (
          'You lost no units.'
        )}{' '}
        {last.survived > 0 && <>{last.survived} survived the fighting.</>}
      </p>
      <p>
        Scout their launch site at <CoordinateLink at={last.origin} inline />. A
        fuel raid can delay their next launch.
      </p>
      <Link
        className={styles.action}
        {...routeTarget(universe, 'reports', origin, last.report)}
      >
        Read combat report <ArrowRight size={16} aria-hidden />
      </Link>
      <Depots scene={scene} />
    </MissionScene>
  )
}

function Depots({ scene }: { scene: Scene }) {
  const now = useTimestampClock()
  const depots = scene.depots ?? (scene.depot ? [scene.depot] : [])
  if (!depots.length) return null
  return (
    <ul className={styles.depots} aria-label="Sons supply line">
      {depots.map(({ name, coordinates, arrival }) => (
        <li key={name}>
          <CoordinateLink
            at={coordinates}
            label={name}
            className={styles.destination}
          >
            {name} {address({ coordinates })}
          </CoordinateLink>
          <span>{name === 'Ash Depot' ? 'Main base' : 'Fuel stop'}</span>
          {arrival !== null && arrival > now && (
            <span className={styles.arrival}>
              Convoy due <Timestamp value={arrival} defaultView="local" />
            </span>
          )}
        </li>
      ))}
    </ul>
  )
}

export function Warfare({ data, universe, origin }: Props) {
  const scene = data.warfare
  if (!scene) return null
  const { threat, last, vigil, sons, bell } = scene
  if (threat) return <Incoming threat={threat} universe={universe} />
  if (last && !sons)
    return (
      <Aftermath
        scene={scene}
        last={last}
        universe={universe}
        origin={origin}
      />
    )
  return (
    <MissionScene
      priority={40}
      art="battleship"
      summary={
        sons
          ? 'Protect the depots at Vigil'
          : bell
            ? 'Watch for raids on returning fleets'
            : 'Scout the Sons’ depots'
      }
      title={sons ? 'Guard the supply line' : 'The Sons strike back'}
    >
      <p>
        {sons ? (
          <>
            Send a Hold to guard a depot, or bring fuel to Vigil{' '}
            <CoordinateLink at={vigil} inline />.
          </>
        ) : (
          <>
            {bell ? (
              <>
                The Bell, the moon above Vigil{' '}
                <CoordinateLink at={vigil} target="moon" inline />, can spot
                returning fleets.
              </>
            ) : (
              'The Bell is gone, but the Sons can still send probes.'
            )}{' '}
            Scout a depot before you raid it. Stealing fuel can delay their next
            launch. You can also keep salvaging below.
          </>
        )}
      </p>
      <Depots scene={scene} />
    </MissionScene>
  )
}
