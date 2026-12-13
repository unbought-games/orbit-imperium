import { utc, sighting, timing } from './sighting'
import { ArrowRight } from 'lucide-react'
import { galaxyTarget } from '../../shell/galaxy-location'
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
    <MissionScene priority={100} title="The Sons are coming">
      <p>
        {threat.homecoming ? (
          sighting(threat.ships, threat.ship, threat.homecoming)
        ) : (
          <>A Sons probe scouted your planet.</>
        )}{' '}
        Their raid reaches <CoordinateLink at={threat.target} inline /> at{' '}
        <strong>{utc(threat.impact)}</strong>.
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
  depot,
  origin,
  universe,
}: {
  last: NonNullable<Scene['last']>
  depot: Scene['depot']
  origin: string
  universe: string
}) {
  const won = last.outcome === 'DefenderVictory'
  return (
    <MissionScene
      priority={40}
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
          sighting(last.ships, last.ship, last.homecoming) +
          timing(last.impact, last.homecoming)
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
        Scout their launch site at <CoordinateLink at={last.origin} inline />.
        Taking fuel there can stop another raid.{' '}
        {depot?.arrival && (
          <>
            Reinforcements reach {depot.name}{' '}
            <CoordinateLink at={depot.coordinates} inline /> at{' '}
            {utc(depot.arrival)}.
          </>
        )}
      </p>
      <Link
        className={styles.action}
        {...routeTarget(universe, 'reports', origin, last.report)}
      >
        Read combat report <ArrowRight size={16} aria-hidden />
      </Link>
    </MissionScene>
  )
}

export function Warfare({ data, universe, origin }: Props) {
  const scene = data.warfare
  if (!scene) return null
  const { threat, last, depot, vigil, sons, bell } = scene
  if (threat) return <Incoming threat={threat} universe={universe} />
  if (last && !sons)
    return (
      <Aftermath
        depot={depot}
        last={last}
        universe={universe}
        origin={origin}
      />
    )
  const at = depot?.coordinates ?? vigil
  const name = depot?.name ?? 'Vigil'
  return (
    <MissionScene
      priority={40}
      title={
        sons
          ? 'Guard the supply line'
          : bell
            ? 'The Bell strikes back'
            : 'The Sons keep raiding'
      }
    >
      <p>
        {sons ? (
          'Your alliance needs fuel to keep its ships flying.'
        ) : (
          <>
            The Sons fear that flying through 101 could lead strangers back to
            us.{' '}
            {bell ? (
              <>
                The Bell, their moon above Vigil{' '}
                <CoordinateLink at={vigil} inline />, can see when ships will
                get home.
              </>
            ) : (
              'Their moon is gone, but raiders can still send probes.'
            )}
          </>
        )}
      </p>
      <p>
        {depot?.arrival ? (
          <>
            Escorts and cargo are due at {name} at{' '}
            <strong>{utc(depot.arrival)}</strong>.{' '}
          </>
        ) : null}
        {sons
          ? 'Send a Hold to defend the supply line.'
          : 'Send a probe. Stealing fuel here can delay the next raid.'}
      </p>
      <Link
        className={styles.action}
        {...galaxyTarget(universe, origin, { ...at, target: 'planet' })}
      >
        View {name} [{at.galaxy}:{at.system}:{at.position}]{' '}
        <ArrowRight size={16} aria-hidden />
      </Link>
    </MissionScene>
  )
}
