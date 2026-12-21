import { useState } from 'react'
import { useStore } from 'zustand'
import { Swords, Radar, Shield, Recycle, Rocket, Users } from 'lucide-react'
import { currentServerTime } from '../../client-model/game-projection'
import { useGameScreen } from '../../shell/screen-context'
import { routeTarget } from '../../shell/route-target'
import { Button, ButtonLink } from '../../ui/button'
import { Timestamp } from '../../ui/timestamp'
import { Link } from '../../ui/link'
import { Disclosure } from '../../ui/disclosure'
import { label } from '../../ui/format'
import { CoordinateLink } from '../coordinate-link'
import { MissionScene } from '../salvage/mission-story'
import { attackGroupStatus } from '../attack-group-model'
import { PlayerName } from '../player-name'
import { Cargo } from '../keel/crossing'
import { Amounts } from '../keel/shared'
import { cutoff, needs, has } from '../keel/model'
import type { Briefing } from '../salvage/actions'
import {
  invitationLabel,
  fieldAmounts,
  matchHull,
  samePlace,
  recoveryQuote,
  type Scene,
  type Field,
} from './salvage'
import styles from './anchorage.module.css'

type Props = { data: Briefing; scene: Scene; origin: string; universe: string }
function Recovery({
  field,
  scene,
  origin,
  universe,
}: Props & { field: Field }) {
  const { model, prepareDispatch, body, view } = useGameScreen()
  const now = useStore(model.store, currentServerTime)
  const n = body?.inventories.find(
    (i) => i.item.kind === 'Ship' && i.item.id === 'Recycler',
  )?.count
  const [result, setResult] = useState<
    ReturnType<typeof recoveryQuote> | 'busy' | 'error'
  >()
  const target = {
    type: 'Debris' as const,
    coordinates: scene.base,
    field_identity: field.field_identity,
  }
  async function quote() {
    if (!n) return
    setResult('busy')
    try {
      const terms = await model.world({
        type: 'FleetQuote',
        intent: {
          origin,
          mission: 'Harvest',
          destination: target,
          speed_percent: 100,
          ships: [
            { owner: view.binding.player, ship_type: 'Recycler', count: n },
          ],
          cargo: { metal: '0', crystal: '0', deuterium: '0' },
        },
      })
      if (!terms || !('terms_hash' in terms) || !('maximum_payload' in terms))
        throw Error('Quote unavailable')
      setResult(recoveryQuote(terms))
    } catch {
      setResult('error')
    }
  }
  return (
    <div className={styles.block}>
      <strong>Still in orbit</strong>
      <Amounts value={fieldAmounts(field)} />
      <p>
        Anyone can harvest. The first recyclers to arrive take their share, even
        if they sat out the fight.
      </p>
      {n && BigInt(n) > 0n ? (
        <>
          <div className={styles.actions}>
            <Button disabled={result === 'busy'} onClick={quote}>
              <Recycle size={16} aria-hidden />
              Quote {Number(n).toLocaleString()}{' '}
              {n === '1' ? 'recycler' : 'recyclers'}
            </Button>
            <Button
              variant="secondary"
              onClick={() =>
                prepareDispatch({
                  origin,
                  coordinates: scene.base,
                  mission: 'Harvest',
                  target,
                  ships: { Recycler: n },
                  speed: 100,
                })
              }
            >
              Plan harvest
            </Button>
          </div>
          {result === 'error' ? (
            <p role="alert">
              No quote for this fleet. Check fuel and slots or try fewer
              recyclers in Dispatch.
            </p>
          ) : (
            result &&
            result !== 'busy' && (
              <div role="status">
                <p>
                  Up to {result.capacity.toLocaleString()} resources ·{' '}
                  {result.fuel.toLocaleString()} deuterium for flight
                </p>
                <p>
                  Launch now to arrive{' '}
                  <Timestamp
                    value={now + result.duration}
                    defaultView="local"
                  />{' '}
                  and return{' '}
                  <Timestamp
                    value={now + 2 * result.duration}
                    defaultView="local"
                  />
                  .
                </p>
                {now + 2 * result.duration >= cutoff && (
                  <p>
                    Too late to send this load onward to Keel before the dock
                    closes.
                  </p>
                )}
              </div>
            )
          )}
        </>
      ) : (
        <ButtonLink
          variant="secondary"
          {...routeTarget(universe, 'shipyard', origin, 'Recycler')}
        >
          Build recyclers
        </ButtonLink>
      )}
    </div>
  )
}
function Coordination({ scene, origin }: Props) {
  const { model, view, prepareDispatch } = useGameScreen()
  const now = useStore(model.store, currentServerTime)
  if (!('missions' in view)) return null
  const groups =
    view.attack_groups?.filter(
      (g) =>
        samePlace(g.coordinates, scene.base) &&
        g.target.type === 'Body' &&
        g.target.expected_kind === 'Planet',
    ) ?? []
  const out = view.missions.fleets.filter((f) =>
    samePlace(f.destination, scene.base),
  )
  return (
    <>
      {out.map((f) => (
        <div key={f.id}>
          {label(f.intent.mission)} ·{' '}
          {f.leg === 'Returning' ? 'Home' : 'Arrival'}{' '}
          <Timestamp value={f.due_at} defaultView="local" />
        </div>
      ))}
      {groups.map((g) => {
        const status = attackGroupStatus(g, now)
        return (
          <div className={styles.block} key={g.id}>
            <strong>
              {view.binding.player === g.initiator
                ? 'Your attack group'
                : 'Allied attack'}{' '}
              · {status.owners}/5 captains · {g.members.length}/16 fleets
            </strong>
            <div>
              Led by{' '}
              <PlayerName player={g.initiator} names={view.player_names} /> ·
              Impact <Timestamp value={g.arrival_at} defaultView="local" />
            </div>
            {g.initiator_slowest && (
              <span>
                Lead fleet’s slowest ship · {label(g.initiator_slowest)}
              </span>
            )}
            {status.canJoin ? (
              <>
                <p>
                  Longest flight that can join now ·{' '}
                  {Math.floor(((g.arrival_at - now) * 1.3) / 60000)}m{' '}
                  {Math.floor(((g.arrival_at - now) * 1.3) / 1000) % 60}s.
                  Dispatch checks your ships and speed.
                </p>
                <Button
                  onClick={() =>
                    prepareDispatch({
                      mission: 'Attack',
                      target: g.target,
                      coordinates: scene.base,
                      origin,
                      attackGroup: g.id,
                    })
                  }
                >
                  <Users size={16} aria-hidden />
                  Join attack
                </Button>
              </>
            ) : (
              <span>
                {invitationLabel(g, now, view.binding.player)}. Try a separate
                attack or send recyclers when debris appears.
              </span>
            )}
          </div>
        )
      })}
    </>
  )
}
function Receipts({ scene, origin, universe }: Props) {
  const rows = scene.anchorage.service
  if (!rows.length) return null
  return (
    <Disclosure summary="Your part in the battle">
      {rows.map((v) => (
        <div key={v.report} className={styles.block}>
          <Link {...routeTarget(universe, 'reports', origin, v.report)}>
            {v.role === 'attack'
              ? 'Attacked Red Anchorage'
              : v.role === 'hold'
                ? 'Defended on Hold'
                : 'Recovered from the field'}
          </Link>
          <Timestamp value={v.at} defaultView="local" />
          {v.recovered && <Amounts value={v.recovered} />}
          {v.home ? (
            <span>
              Due home <Timestamp value={v.home} />
            </span>
          ) : v.returned ? (
            <span>Returned to port</span>
          ) : null}
        </div>
      ))}
    </Disclosure>
  )
}

export function Anchorage(props: Props) {
  const { scene, data, universe, origin } = props
  const { prepareDispatch, body, view } = useGameScreen()
  const { scan, last } = scene.anchorage
  const field = last ? scene.anchorage.field : null
  const sons = data.keel?.sons ?? data.recruitment?.membership === 'sons'
  const scout = () =>
    prepareDispatch({
      origin,
      coordinates: scene.base,
      targetKind: 'planet',
      mission: 'Espionage',
    })
  const yard = data.keel
  const share = scan?.estimate && matchHull(data, scan.estimate)
  const next = yard?.next_shift
  const hits = !!last && (!scan || last.at >= scan.at)
  const wiped = !!last && !last.survivors
  const current = !!scan?.estimate && !hits
  const invite =
    'attack_groups' in view &&
    view.attack_groups?.some(
      (g) => samePlace(g.coordinates, scene.base) && g.can_join,
    )
  const freight = yard?.open && (has(needs(yard)) || has(needs(yard, true)))
  return (
    <MissionScene
      priority={field ? 87 : scene.active ? 80 : 35}
      title={
        field
          ? 'Race for the wreckage'
          : wiped
            ? 'The anchorage fell'
            : invite
              ? 'Rally at Red Anchorage'
              : sons
                ? 'Defend Red Anchorage'
                : 'Break the fleet'
      }
      art={field ? 'recycler' : 'destroyer'}
      summary={
        field
          ? 'Harvest before rival crews arrive'
          : 'Red Anchorage · System ' + scene.base.system
      }
    >
      <div className={styles.grid}>
        <div className={styles.orders}>
          <div className={styles.tag}>
            Red Anchorage <CoordinateLink at={scene.base} inline />
          </div>
          {!sons && <Coordination {...props} />}
          {last ? (
            <div className={styles.block}>
              <strong>
                {last.survivors
                  ? 'The Sons still had ships after the battle.'
                  : 'The stationed fleet was wiped out.'}
              </strong>
              <div>
                {label(last.outcome)} ·{' '}
                <Timestamp value={last.at} defaultView="local" />
              </div>
              <span>Wreckage created by both sides</span>
              <Amounts value={last.wreckage} />
              {!field && (
                <p>No visible field remains. Check Galaxy for new debris.</p>
              )}
            </div>
          ) : (
            <p>
              {sons
                ? 'The ark builders want our ships for scrap. Scout incoming threats and send a Hold to defend the anchorage.'
                : 'The Sons have gathered a fleet near Keel Station. Break their line and the wreckage could supply the ark.'}
            </p>
          )}
          {scene.active && !wiped && (
            <p>
              Formation on station through{' '}
              <Timestamp value={scene.ends} defaultView="local" /> unless
              destroyed.
            </p>
          )}
          {field && (
            <Recovery
              {...props}
              field={field}
              key={
                origin +
                field.field_identity +
                JSON.stringify(body?.inventories)
              }
            />
          )}
          {scan && !hits ? (
            <div className={styles.block}>
              <span>
                Your scout observed the planet{' '}
                <Timestamp value={scan.at} defaultView="local" />.
              </span>
              {scan.estimate ? (
                <>
                  {!sons && (
                    <p>
                      “You asked where we’d find enough metal to build her. I’m
                      looking at it.”
                    </p>
                  )}
                  <strong>Possible salvage if every observed ship falls</strong>
                  <Amounts value={scan.estimate} />
                  {!sons && share && (
                    <>
                      <span>Could fill these remaining hull needs</span>
                      <Amounts value={share} />
                    </>
                  )}
                  <p>Ships can move. Simulate the fight before committing.</p>
                </>
              ) : (
                <p>
                  Fleet strength unknown. Try more probes for a deeper scan.
                </p>
              )}
              <ButtonLink
                variant={
                  field || invite || sons || !current ? 'secondary' : 'primary'
                }
                {...routeTarget(universe, 'reports', origin, scan.report)}
              >
                Open scout report & simulate
              </ButtonLink>
            </div>
          ) : wiped ? (
            <p>Scout again to check for visiting guards.</p>
          ) : (
            !sons && (
              <p>
                Fleet strength unknown. Send probes to see what guards the
                planet.
              </p>
            )
          )}
          <div className={styles.actions}>
            <Button
              variant={
                field || sons || current || invite || wiped
                  ? 'secondary'
                  : 'primary'
              }
              onClick={scout}
            >
              <Radar size={16} aria-hidden />
              Scout planet
            </Button>
            {sons && !wiped && (
              <Button
                onClick={() =>
                  prepareDispatch({
                    origin,
                    coordinates: scene.base,
                    targetKind: 'planet',
                    mission: 'Hold',
                    holdHours: 4,
                  })
                }
              >
                <Shield size={16} aria-hidden />
                Guard anchorage
              </Button>
            )}
          </div>
          {!sons && !wiped && (
            <>
              {' '}
              <div className={styles.actions}>
                <Button
                  variant="secondary"
                  onClick={() =>
                    prepareDispatch({
                      origin,
                      coordinates: scene.base,
                      targetKind: 'planet',
                      mission: 'Attack',
                    })
                  }
                >
                  <Swords size={16} aria-hidden />
                  Plan attack
                </Button>
                <ButtonLink
                  variant="secondary"
                  {...routeTarget(universe, 'fleets', origin)}
                >
                  <Users size={16} aria-hidden />
                  Manage fleets
                </ButtonLink>
              </div>
              <Disclosure summary="How to rally a fleet">
                <p>
                  Launch an Attack with your slowest ships first. In Fleets,
                  choose Create attack group and invite pilots. Inviting a pilot
                  shares the group’s fleet details with them.
                </p>
                <p>
                  Up to five captains and sixteen fleets can join. Each flight
                  can take up to 130% of the time left. A slower join pushes
                  impact back. If you miss the window, try a closer planet or
                  plan a harvest. Each fleet flies home at its own pace. Recheck
                  before launch.
                </p>
                <p>
                  Too late? Try a nearer origin, faster ships or a separate
                  follow-up. A draw can leave a smaller fleet to fight.
                </p>
              </Disclosure>
            </>
          )}
        </div>
        <aside className={styles.side}>
          <div className={styles.art} aria-hidden>
            <img
              src={
                field
                  ? '/art/atlas/objects/recycler-640.webp'
                  : current
                    ? '/art/atlas/objects/battlecruiser-640.webp'
                    : '/art/atlas/objects/espionage-probe-640.webp'
              }
              alt=""
            />
          </div>
          {yard && (
            <div className={styles.block}>
              <strong>
                Keel Station <CoordinateLink at={yard.coordinates} inline />
              </strong>
              <p>
                {sons
                  ? 'Watch for enemy deliveries and raid the dock before installation.'
                  : !freight
                    ? 'Keel is not accepting more cargo. Check your dock receipts below.'
                    : 'Bring the haul home first. Send a separate Transport to Keel. Guard the dock on Hold until installation.'}
              </p>
              <span>
                Last docking <Timestamp value={cutoff} defaultView="local" />
              </span>
              {next && (
                <span>
                  Next shift <Timestamp value={next} defaultView="local" />
                </span>
              )}
              {!sons && freight && (
                <Button
                  variant="secondary"
                  onClick={() =>
                    prepareDispatch({
                      origin,
                      coordinates: yard.coordinates,
                      mission: 'Transport',
                      target: {
                        type: 'Body',
                        id: yard.planet,
                        expected_kind: 'Planet',
                        expected_owner: yard.civilian,
                      },
                    })
                  }
                >
                  <Rocket size={16} aria-hidden />
                  Load for Keel
                </Button>
              )}
              {yard.latest && (
                <>
                  <Link
                    {...routeTarget(
                      universe,
                      'reports',
                      origin,
                      yard.latest.report,
                    )}
                  >
                    Your last delivery
                  </Link>
                  <Cargo load={yard.latest} />
                </>
              )}
            </div>
          )}
          <Receipts {...props} />
        </aside>
      </div>
    </MissionScene>
  )
}
