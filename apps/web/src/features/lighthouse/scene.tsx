import { Timestamp } from '../../ui/timestamp'
import { Anchorage } from './anchorage'
import { useState } from 'react'
import { useGameScreen } from '../../shell/screen-context'
import { routeTarget } from '../../shell/route-target'
import { resolvePlanetArt } from '../../ui/artwork'
import { Button, ButtonLink } from '../../ui/button'
import { Disclosure } from '../../ui/disclosure'
import { Link } from '../../ui/link'
import { Select, Textarea } from '../../ui/form'
import { coordinates } from '../../ui/format'
import { useTimestampClock } from '../../ui/use-timestamp-clock'
import { PlayerName } from '../player-name'
import { CoordinateLink } from '../coordinate-link'
import { MissionScene } from '../salvage/mission-story'
import type { Action, Briefing } from '../salvage/actions'
import { Hold } from './hold'
import { instant } from './timing'
import styles from './scene.module.css'

type Scene = NonNullable<Briefing['lighthouse']>
type World = Scene['worlds'][number]
type Props = {
  universe: string
  origin: string
  data: Briefing
  act: (action: Action) => void
  busy: boolean
}
const number = (n: number) => n.toLocaleString('en-US')
function Captain({ player }: { player: string }) {
  const { view } = useGameScreen()
  return player === view.binding.player ? (
    <>you</>
  ) : (
    <PlayerName
      player={player}
      names={'player_names' in view ? view.player_names : undefined}
    />
  )
}
function Orbit({ w }: { w: World }) {
  const light = w.power
    ? Math.ceil(36 * Math.min(1, w.power.gross / 300000))
    : 0
  return (
    <div aria-hidden className={styles.orbit}>
      <img
        className={styles.planet}
        src={resolvePlanetArt(w.coordinates.position).src}
        alt=""
      />
      <svg viewBox="0 0 360 200">
        <g transform="rotate(-18 180 100)">
          <ellipse
            cx="180"
            cy="100"
            rx="143"
            ry="46"
            fill="none"
            stroke="#8cbbd75c"
          />
          {Array.from({ length: light }, (_, i) => (
            <circle
              key={i}
              cx={180 + 143 * Math.cos(i * 2.4)}
              cy={100 + 46 * Math.sin(i * 2.4)}
              r="2.3"
              fill="#fff2c2"
            />
          ))}
        </g>
      </svg>
      <img
        className={w.impactAt ? styles.fleet : styles.satellite}
        src={
          '/art/atlas/objects/' +
          (w.impactAt
            ? 'battleship'
            : w.incomingProbe
              ? 'espionage-probe'
              : w.earned
                ? 'dreadnought'
                : 'solar-satellite') +
          '-320.webp'
        }
        alt=""
      />
    </div>
  )
}

function Host({ w, props }: { w: World; props: Props }) {
  const { act, busy, universe } = props
  const { power: p, impactAt: impact, last } = w
  if (!p) return null
  const send = (order: 'volunteer' | 'distress' | 'withdraw') =>
    act({
      type: 'Lighthouse',
      planet: w.planet,
      previous: w.previous ?? null,
      order,
    })
  const page = (kind: 'research' | 'shipyard' | 'facilities', id: string) =>
    routeTarget(universe, kind, w.planet, id)
  const short = Math.max(0, 300000 - p.gross)
  return (
    <>
      {impact && (
        <>
          <p>
            The Sons attack <strong>{w.name}</strong>{' '}
            <CoordinateLink at={w.coordinates} inline /> on{' '}
            <strong className={styles.danger}>
              <Timestamp value={impact} defaultView="local" />
            </strong>
            .{' '}
            {w.cover
              ? w.cover === 1
                ? 'One allied Hold covers impact.'
                : w.cover + ' allied Holds cover impact.'
              : 'No allied Hold covers impact.'}
          </p>
          <p>
            {w.earned
              ? 'Graviton is safe. Ships and stores are still at risk.'
              : 'Protect the satellites or lose the power for Graviton and delay the Dreadnought.'}
          </p>
          <div className={styles.actions}>
            <ButtonLink
              size="small"
              {...routeTarget(universe, 'overview', w.planet)}
              hash="fleet-movements"
            >
              View incoming fleet
            </ButtonLink>
            <Link {...routeTarget(universe, 'fleets', w.planet)}>
              Move ships out
            </Link>
          </div>
          <Disclosure
            summary={w.distress ? 'Distress call published' : 'Call for help'}
          >
            <Textarea
              aria-label="Distress call"
              rows={3}
              defaultValue={
                'Can you Hold over ' +
                w.name +
                ' ' +
                coordinates(w) +
                ' through ' +
                instant(impact) +
                '? The Sons are coming for the satellites. Bring everything.'
              }
              onFocus={(e) => e.target.select()}
            />
            <p>
              Copy this into{' '}
              <Link {...routeTarget(universe, 'messages', w.planet)}>
                a message
              </Link>{' '}
              or share it with your alliance.
            </p>
            {w.distress ? (
              <p role="status">
                Everyone can see your location and impact time in the log. Your
                message stays private until you send it.
              </p>
            ) : (
              <Button
                size="small"
                disabled={busy}
                onClick={() => send('distress')}
              >
                Publish location and impact to all
              </Button>
            )}
          </Disclosure>
        </>
      )}
      {last && (
        <>
          <p>
            {last.outcome === 'DefenderVictory'
              ? 'The guard held.'
              : last.outcome === 'AttackerVictory'
                ? 'The Sons broke through.'
                : 'Neither fleet took the field.'}{' '}
            <Timestamp value={last.at} defaultView="local" /> · You lost{' '}
            {number(last.lost)} units. {number(last.satellites)} satellites
            survived with {number(last.gross)} gross power.{' '}
          </p>
          <p>
            On station ·{' '}
            {last.defenders.map((player, i) => (
              <span key={player}>
                {i ? ', ' : ' '}
                <Captain player={player} />
              </span>
            ))}
            .{' '}
            {w.report && (
              <Link {...routeTarget(universe, 'reports', w.planet, w.report)}>
                Combat report
              </Link>
            )}
          </p>
        </>
      )}
      {!impact && (
        <p>
          <strong>{w.name}</strong> <CoordinateLink at={w.coordinates} inline />{' '}
          ·{' '}
          {!props.data.lighthouse?.bell
            ? 'The Bell is gone. The battle for the ark continues.'
            : w.sons
              ? 'Protect the Bell. An enemy Dreadnought can destroy your alliance’s moon.'
              : last && !w.earned && short > 0 && !p.ready && w.lab
                ? 'Rebuild the array for Graviton.'
                : w.earned
                  ? 'Graviton is yours. Fit a Dreadnought to break the enemy moon.'
                  : w.lab
                    ? 'Power Graviton to build the Dreadnought that can break the Sons’ moon.'
                    : 'Graviton needs Lab 12. Scout Red Anchorage while other crews build a Dreadnought to break their moon.'}
        </p>
      )}
      {!w.earned && w.lab && (
        <>
          <p>
            <strong>{number(p.gross)} / 300,000 energy</strong> ·{' '}
            {number(p.satellites)} satellites online
            {p.queued > 0 ? ' · ' + number(p.queued) + ' queued' : ''}
          </p>
          <p>
            {!short ? (
              'Start Graviton now. It takes one second.'
            ) : p.ready ? (
              <>
                Graviton ready at current output · <Timestamp value={p.ready} />
                .
              </>
            ) : p.missing === null ? (
              'Check satellite output in Resources.'
            ) : (
              number(short) +
              ' short. Order ' +
              number(Math.max(0, p.missing - p.queued)) +
              ' more satellites.'
            )}
          </p>
        </>
      )}
      {w.supply && (
        <p>
          {w.supply.delivered ? (
            <>
              Reserve delivery recorded{' '}
              <Timestamp value={w.supply.delivered} defaultView="local" />
            </>
          ) : (
            <>
              Reserve due <Timestamp value={w.supply.release} />. Guard the
              materials until you order.
            </>
          )}
        </p>
      )}
      {(w.contact || w.incomingProbe) && !impact && (
        <p className={styles.danger}>
          {w.contact ? (
            <>
              Sons probe contact ·{' '}
              <Timestamp value={w.contact} defaultView="local" />.{' '}
            </>
          ) : (
            ''
          )}
          {w.incomingProbe ? (
            <>
              Probe inbound · <Timestamp value={w.incomingProbe} />.
            </>
          ) : (
            ''
          )}
        </p>
      )}
      <div className={styles.actions}>
        {w.earned ? (
          <ButtonLink size="small" {...page('shipyard', 'Dreadnought')}>
            Inspect Dreadnought
          </ButtonLink>
        ) : !w.lab ? (
          <Link {...page('facilities', 'ResearchLab')}>Inspect lab</Link>
        ) : short ? (
          <Link {...page('shipyard', 'SolarSatellite')}>
            {p.ready ? 'Check satellite queue' : 'Build satellites'}
          </Link>
        ) : (
          <ButtonLink size="small" {...page('research', 'GravitonTechnology')}>
            Review Graviton
          </ButtonLink>
        )}
        {w.published && (
          <Button
            size="small"
            variant="secondary"
            disabled={busy}
            onClick={() => send('withdraw')}
          >
            Hide public call
          </Button>
        )}
      </div>
      {!impact &&
        !w.published &&
        w.lab &&
        !w.earned &&
        !w.sons &&
        short > 0 &&
        p.missing !== null && (
          <Disclosure
            summary={
              last && !p.ready ? 'Request a rebuild' : 'Volunteer this planet'
            }
          >
            <p>
              Publish your name and location to everyone, including the Sons.
              Request limited satellite supplies for any shortfall. You still
              place the order at the yard.
            </p>
            <Button
              size="small"
              disabled={busy}
              onClick={() => send('volunteer')}
            >
              Publish and request supplies
            </Button>
          </Disclosure>
        )}
      {w.published && !w.distress && (
        <p role="status">
          {w.supply || p.ready
            ? null
            : 'No reserve delivery confirmed. Arrange a transport. '}
          Everyone can see your location. Hiding the call won’t recall flights.
          {w.contact || w.incomingProbe
            ? ' Probes can still come during construction.'
            : ''}
        </p>
      )}
    </>
  )
}

function Pilot({
  w,
  sons,
  origin,
}: {
  w: World
  sons: boolean
  origin: string
}) {
  const { prepareDispatch, body } = useGameScreen()
  const now = useTimestampClock()
  const impact = w.impactAt
  return (
    <>
      <p>
        <Captain player={w.player} /> is building an array at {w.name}{' '}
        <CoordinateLink at={w.coordinates} inline /> for Graviton.{' '}
        {sons
          ? 'Scout or attack the satellites before a Dreadnought can threaten your moon.'
          : 'Guard the satellites to unlock the moon-killing Dreadnought.'}
      </p>
      {impact && (
        <p>
          The Sons reach the array{' '}
          <strong className={styles.danger}>
            <Timestamp value={impact} defaultView="local" />
          </strong>
          .{' '}
          {impact <= now
            ? 'Check for wreckage.'
            : w.cover
              ? 'Your Hold covers impact.'
              : ''}
        </p>
      )}
      {!sons && impact && impact > now && !w.cover && (
        <Hold
          key={origin + impact + JSON.stringify(body?.inventories)}
          world={w}
          impact={impact}
        />
      )}
      <div className={styles.actions}>
        {sons ? (
          <>
            <Button
              size="small"
              onClick={() =>
                prepareDispatch({
                  coordinates: w.coordinates,
                  targetKind: 'planet',
                  mission: 'Espionage',
                })
              }
            >
              Scout array
            </Button>
            <Button
              variant="secondary"
              size="small"
              onClick={() =>
                prepareDispatch({
                  coordinates: w.coordinates,
                  targetKind: 'planet',
                  mission: 'Attack',
                })
              }
            >
              Plan attack
            </Button>
          </>
        ) : (
          <>
            <Button
              variant="secondary"
              size="small"
              onClick={() =>
                prepareDispatch({
                  coordinates: w.coordinates,
                  targetKind: 'planet',
                  mission: 'Transport',
                })
              }
            >
              Bring fuel
            </Button>
            <Button
              size="small"
              variant="secondary"
              onClick={() =>
                prepareDispatch({
                  coordinates: w.coordinates,
                  targetKind: 'debris',
                  mission: 'Harvest',
                })
              }
            >
              Plan salvage
            </Button>
          </>
        )}
      </div>
    </>
  )
}

export function Lighthouse(props: Props) {
  const [selected, choose] = useState('')
  const scene = props.data.lighthouse
  if (!scene) return null
  return (
    <>
      <Anchorage {...props} scene={scene} />
      {scene.active && scene.worlds.length > 0 && (
        <Watch
          props={props}
          scene={scene}
          selected={selected}
          choose={choose}
        />
      )}
    </>
  )
}

function Watch({
  props,
  scene,
  selected,
  choose,
}: {
  props: Props
  scene: Scene
  selected: string
  choose: (id: string) => void
}) {
  const { prepareDispatch, body } = useGameScreen()
  const localHull = body?.inventories.some(
    (s) =>
      s.item.kind === 'Ship' &&
      s.item.id === 'Dreadnought' &&
      BigInt(s.count) > 0,
  )

  const { firstHull, worlds } = scene
  const mine = worlds.filter((w) => w.mine)
  const danger = mine.find((w) => w.impactAt)
  const active =
    danger ??
    worlds.find((w) => w.impactAt) ??
    worlds.find((w) => w.published) ??
    mine.find((w) => w.previous) ??
    mine.find((w) => w.lab) ??
    mine[0] ??
    worlds[0]
  const w = worlds.find((w) => w.planet === selected) ?? active
  const sons = mine.some((w) => w.sons)
  const title = danger
    ? 'Defend ' + danger.name
    : w.impactAt
      ? sons
        ? 'Strike the array'
        : 'Answer the call'
      : w.last && !w.earned
        ? 'After the battle'
        : w.earned
          ? 'Graviton online'
          : 'The Lighthouse'
  return (
    <MissionScene
      art="solar-satellite"
      summary={
        w.name +
        ' ' +
        coordinates(w) +
        (w.impactAt
          ? ' · Impact'
          : w.power?.ready
            ? ' · Graviton forecast'
            : ' · Watch ends')
      }
      when={w.impactAt ?? w.power?.ready ?? scene.ends}
      priority={
        danger
          ? 99
          : active.impactAt
            ? 92
            : active.published || active.previous || active.earned || active.lab
              ? 75
              : 50
      }
      title={title}
    >
      <div className={styles.scene}>
        <Orbit w={w} />
        <div className={styles.orders}>
          {active.impactAt && active !== w && !danger && (
            <Button onClick={() => choose(active.planet)}>
              View attack on {active.name}
            </Button>
          )}
          {danger && danger !== w && (
            <Button onClick={() => choose(danger.planet)}>
              Defend {danger.name}
            </Button>
          )}
          {worlds.length > 1 && (
            <Select
              aria-label="Array location"
              value={w.planet}
              onChange={(e) => choose(e.target.value)}
            >
              {worlds.map((x) => (
                <option key={x.planet} value={x.planet}>
                  {x.name} {coordinates(x)} · {x.mine ? 'Yours' : 'Volunteer'}
                  {x.impactAt ? ' · Attack' : ''}
                </option>
              ))}
            </Select>
          )}
          {w.mine ? (
            <Host key={w.planet + w.impactAt} w={w} props={props} />
          ) : (
            <Pilot key={w.planet} w={w} sons={sons} origin={props.origin} />
          )}
          {firstHull && (
            <p>
              First Dreadnought · <Captain player={firstHull.player} /> finished
              it at {firstHull.yard}{' '}
              <CoordinateLink at={firstHull.coordinates} inline /> on{' '}
              <Timestamp value={firstHull.at} defaultView="local" />.
            </p>
          )}
        </div>
        <p className={styles.station}>
          Probes fly from Last Light{' '}
          <CoordinateLink at={scene.outpost} inline />. Watch ends{' '}
          <Timestamp value={scene.ends} defaultView="local" />.
        </p>
        {localHull && scene.bell && !sons && props.data.recruitment && (
          <Button
            variant="secondary"
            onClick={() =>
              prepareDispatch({
                origin: props.origin,
                coordinates: props.data.recruitment!.vigil,
                targetKind: 'moon',
                mission: 'DestroyMoon',
              })
            }
          >
            Plan strike on the Bell
          </Button>
        )}
      </div>
    </MissionScene>
  )
}
