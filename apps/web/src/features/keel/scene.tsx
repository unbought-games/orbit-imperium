import { useState, useRef } from 'react'
import { Button } from '../../ui/button'
import { Drydock } from './drydock'
import { Terms, History, Latest } from './crossing'
import { Disclosure } from '../../ui/disclosure'
import { useGameScreen } from '../../shell/screen-context'
import { coordinates } from '../../ui/format'
import { PlayerName } from '../player-name'
import { CoordinateLink } from '../coordinate-link'
import { MissionScene } from '../salvage/mission-story'
import type { Briefing } from '../salvage/actions'
import { MailProblem, mailCondition } from '../social/mail-problem'
import { definiteMutationResponse } from '../../client-model/command-window'
import {
  difference,
  guardHours,
  cutoff,
  yardPlan,
  needs,
  utc,
  has,
  type Yard,
} from './model'
import { Amounts, Deadlines } from './shared'
import styles from './yard.module.css'

function Friend({
  yard,
  disabled,
  primary,
}: {
  yard: Yard
  disabled: boolean
  primary: boolean
}) {
  const { model } = useGameScreen()
  const [state, set] = useState<'ready' | 'busy' | 'sent'>('ready')
  const [problem, fail] = useState('')
  const key = useRef<string | undefined>(undefined)
  async function request() {
    set('busy')
    fail('')
    try {
      key.current ??= await model.newCommandId()
      const res = await model.socialCommand({
        command_id: key.current,
        action: { type: 'RequestFriend', player: yard.civilian },
      })
      if (!res) throw Error('Unconfirmed friend request')
      set('sent')
    } catch (e) {
      if (definiteMutationResponse(e)) key.current = undefined
      set('ready')
      fail(mailCondition(e))
    }
  }
  if (problem)
    return (
      <MailProblem
        site="S001_KEEL_FRIEND"
        operation="Request friendship with the civilian crew"
        condition={problem}
        message="We couldn’t confirm your request. Check Friends or try again."
        retry={request}
      />
    )
  if (state === 'sent')
    return (
      <span role="status">
        Request sent. When the crew accepts, choose Hold here.
      </span>
    )
  return (
    <Button
      size="small"
      variant={primary ? 'primary' : 'secondary'}
      disabled={disabled || state === 'busy'}
      onClick={request}
    >
      Befriend the crew
    </Button>
  )
}
export function KeelScene({
  data,
  busy,
  origin,
}: {
  data: Briefing
  busy: boolean
  origin: string
}) {
  const { prepareDispatch } = useGameScreen()
  const y = data.keel
  if (!y) return null
  const { lit, next, call, hull, extra } = yardPlan(y)
  const a = y.ark
  const ended = !!a?.reveal
  const raid = !ended && !!y.sons && (has(y.dock) || has(y.sponsored))
  const freight = y.open && (has(needs(y)) || has(needs(y, true)))
  const others = difference(
    y.dock,
    y.latest?.purpose === 'ark' ? y.latest.waiting : {},
  )
  const guardFirst = !!y.next_shift || !freight
  const fly = (mission: 'Transport' | 'Hold' | 'Attack') =>
    prepareDispatch({
      origin,
      coordinates: y.coordinates,
      mission,
      target: {
        type: 'Body',
        id: y.planet,
        expected_kind: 'Planet',
        expected_owner: y.civilian,
      },
      holdHours: mission === 'Hold' ? guardHours(y) : undefined,
    })
  const transport = (
    <Button
      size="small"
      variant={guardFirst || raid ? 'secondary' : 'primary'}
      disabled={busy}
      onClick={() => fly('Transport')}
    >
      Prepare Transport
    </Button>
  )
  return (
    <MissionScene
      priority={ended ? 95 : 60}
      title={
        a?.reveal
          ? 'The crossing'
          : raid
            ? 'Raid the dock'
            : a?.complete
              ? 'Ready for crossing'
              : lit
                ? 'The hull lights are on'
                : 'Build the ark'
      }
      summary={
        'Keel Station ' +
        coordinates(y) +
        ' · ' +
        (y.next_shift
          ? 'Shift ' + utc(y.next_shift)
          : ended
            ? a.crossed
              ? 'Crossed'
              : 'Crossing failed'
            : freight
              ? 'Load a Transport'
              : 'Freight closed')
      }
    >
      <div className={styles.story}>
        <div className={styles.stage}>
          <div className={styles.orders}>
            <div>
              Keel Station{' '}
              <CoordinateLink at={y.coordinates} target="planet" inline /> ·{' '}
              {ended
                ? 'The civilian crew launched the ark into the wormhole in System 101.'
                : a?.complete
                  ? 'The crew finished the hull for the crossing at System 101.'
                  : 'Civilian crews are building an ark to take survivors through the wormhole in System 101.'}
            </div>
            {a && (
              <div className={styles.chance}>
                <strong>{a.chance / 100}%</strong>{' '}
                {a.reveal ? (
                  a.crossed ? (
                    'Crossed'
                  ) : (
                    'Crossing failed'
                  )
                ) : a.complete ? (
                  'to cross now'
                ) : (
                  <>
                    now · <strong>{a.potential / 100}%</strong> if finished
                  </>
                )}
              </div>
            )}
            <Deadlines />
            {freight && !raid && (
              <div>
                <strong>{call} needed</strong> <Amounts value={next} />
              </div>
            )}
            <Latest yard={y} />
            {raid ? (
              <div>
                Fly for the Sons. Take supplies before the crew puts them out of
                reach. {y.next_shift && 'Next shift ' + utc(y.next_shift) + '.'}
              </div>
            ) : y.next_shift ? (
              <div>
                Guard the dock until <strong>{utc(y.next_shift)}</strong>.
                Raiders can steal waiting cargo.
              </div>
            ) : freight ? (
              <div>
                {has(needs(y))
                  ? 'Transport supplies. Guard them until the shift.'
                  : 'Select Station defenses in Transport to fund the battery.'}
              </div>
            ) : !y.open ? (
              <div>
                {a?.reveal
                  ? 'See the roll under Crossing odds.'
                  : y.paused
                    ? 'Freight paused. Ships already flying can still dock.'
                    : (y.observed_at ?? 0) > cutoff
                      ? 'Last dock passed. Check the shift record below.'
                      : y.freight_at &&
                          y.observed_at &&
                          y.freight_at > y.observed_at
                        ? 'Freight closed · Scheduled opening ' +
                          utc(y.freight_at)
                        : 'Freight is closed.'}
              </div>
            ) : (
              <div>All requests filled. Guard the station.</div>
            )}
            {(has(others) || has(y.sponsored)) && (
              <div>
                {has(others) && (
                  <>
                    On dock <Amounts value={y.dock} />
                  </>
                )}
                {has(y.sponsored) && (
                  <>
                    {' '}
                    Battery <Amounts value={y.sponsored} />
                  </>
                )}
              </div>
            )}
            {!ended && (
              <>
                <div className={styles.line}>
                  {raid && (
                    <Button
                      size="small"
                      disabled={busy}
                      onClick={() => fly('Attack')}
                    >
                      Prepare raid
                    </Button>
                  )}
                  {!guardFirst && freight && transport}
                  {y.friend ? (
                    <Button
                      size="small"
                      variant={guardFirst && !raid ? 'primary' : 'secondary'}
                      disabled={busy}
                      onClick={() => fly('Hold')}
                    >
                      Prepare Hold
                    </Button>
                  ) : y.paused ? (
                    <span>The crew has paused friend requests.</span>
                  ) : (
                    <Friend
                      primary={guardFirst && !raid}
                      key={y.civilian}
                      yard={y}
                      disabled={busy}
                    />
                  )}
                  {guardFirst && freight && transport}
                </div>
                {!y.friend && !y.paused && (
                  <span>Friends can defend the yard on Hold.</span>
                )}
              </>
            )}
          </div>
          <Drydock yard={y} />
        </div>
        <History yard={y} />
        {y.battle && (
          <p>
            <PlayerName
              player={y.battle.leader.player}
              fallback={y.battle.leader.name}
            />{' '}
            led the raid on {utc(y.battle.at)}.
            {y.battle.guards.length > 0 && (
              <>
                {' '}
                On guard{' '}
                {y.battle.guards.map((g, i) => (
                  <span key={g.player}>
                    {i > 0 ? ', ' : ''}
                    <PlayerName player={g.player} fallback={g.name} />
                  </span>
                ))}
                .
              </>
            )}
            {has(y.battle.lost) ? (
              <>
                {' '}
                Stolen <Amounts value={y.battle.lost} />.
              </>
            ) : (
              ' The dock lost no supplies.'
            )}
          </p>
        )}
        <div className={styles.records}>
          {a && <Terms ark={a} />}
          {y.bill && (
            <Disclosure summary="Construction bill and dock stock">
              <div className={styles.bill}>
                {(
                  [
                    ['Hull needs', hull],
                    ...(a ? [['Extra banks', extra] as const] : []),
                    ['On the dock', y.dock],
                    ['Installed', y.installed],
                    ['Hull bill', y.bill],
                  ] as const
                ).map(([title, value]) => (
                  <div key={title}>
                    <strong>{title}</strong>
                    <Amounts value={value} all />
                  </div>
                ))}
                <div>
                  Station defenses · {y.quantity} Rocket Launchers{' '}
                  {y.finishes_at ? (
                    ' · Final unit due ' + utc(y.finishes_at)
                  ) : (
                    <>
                      {' '}
                      {has(needs(y, true)) ? (
                        <>
                          · Still needed <Amounts value={needs(y, true)} />
                        </>
                      ) : (
                        '· Fully funded'
                      )}
                    </>
                  )}
                </div>
              </div>
            </Disclosure>
          )}
        </div>
      </div>
    </MissionScene>
  )
}
