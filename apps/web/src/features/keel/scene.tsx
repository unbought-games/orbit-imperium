import { Radar, Rocket, Shield, Swords, UserPlus } from 'lucide-react'
import { Timestamp } from '../../ui/timestamp'
import { useState, useRef } from 'react'
import { Button } from '../../ui/button'
import { Drydock } from './drydock'
import { Terms, History, Latest, Hull, Odds } from './crossing'
import { Disclosure } from '../../ui/disclosure'
import { useGameScreen } from '../../shell/screen-context'
import { coordinates } from '../../ui/format'
import { PlayerName } from '../player-name'
import { CoordinateLink } from '../coordinate-link'
import { MissionScene } from '../salvage/mission-story'
import type { Briefing } from '../salvage/actions'
import { MailProblem, mailCondition } from '../social/mail-problem'
import { definiteMutationResponse } from '../../client-model/command-window'
import { guardHours, cutoff, yardPlan, needs, has, type Yard } from './model'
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
        Request sent. When the crew accepts, choose Guard dock here.
      </span>
    )
  return (
    <Button
      size="default"
      variant={primary ? 'primary' : 'secondary'}
      disabled={disabled || state === 'busy'}
      onClick={request}
    >
      <UserPlus size={16} aria-hidden /> Befriend crew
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
  const { lit, hull, extra } = yardPlan(y)
  const a = y.ark
  const ended = !!a?.reveal
  const raid = !ended && !!y.sons && (has(y.dock) || has(y.sponsored))
  const freight = y.open && (has(needs(y)) || has(needs(y, true)))
  const guardFirst = (!!y.next_shift && y.friend) || !freight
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
      size="default"
      variant={guardFirst || raid ? 'secondary' : 'primary'}
      disabled={busy}
      onClick={() => fly('Transport')}
    >
      <Rocket size={16} aria-hidden /> Load cargo
    </Button>
  )
  const support = (
    <>
      {!guardFirst && freight && transport}
      {y.friend ? (
        <Button
          size="default"
          variant={guardFirst && !raid ? 'primary' : 'secondary'}
          disabled={busy}
          onClick={() => fly('Hold')}
        >
          <Shield size={16} aria-hidden /> Guard dock
        </Button>
      ) : y.paused ? (
        <span>Friend requests are paused.</span>
      ) : (
        <Friend
          primary={guardFirst && !raid}
          key={y.civilian}
          yard={y}
          disabled={busy}
        />
      )}
      {guardFirst && freight && transport}
    </>
  )
  return (
    <MissionScene
      art="large-cargo"
      when={y.next_shift ?? undefined}
      priority={ended ? 95 : 60}
      title={
        a?.reveal
          ? 'Launch report'
          : y.sons
            ? raid
              ? 'Raid the dock'
              : 'Watch the dock'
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
          ? 'Next shift'
          : ended
            ? a.crossed
              ? 'Crossed'
              : 'Crossing failed'
            : y.sons
              ? 'Watch for cargo'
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
              <CoordinateLink at={y.coordinates} target="planet" inline />
            </div>
            <div>
              {ended ? (
                a.crossed ? (
                  'The survivors escaped.'
                ) : (
                  'The ark did not reach the other side.'
                )
              ) : raid ? (
                'Take the cargo before the crew installs it.'
              ) : y.paused ? (
                'Freight is paused. Ships already flying can still dock.'
              ) : !y.open ? (
                y.observed_at && y.observed_at > cutoff ? (
                  'The dock has closed for launch.'
                ) : y.freight_at &&
                  y.observed_at &&
                  y.freight_at > y.observed_at ? (
                  <>
                    Freight opens <Timestamp value={y.freight_at} />.
                  </>
                ) : (
                  'Freight is closed.'
                )
              ) : y.sons ? (
                'The dock is empty. Watch for incoming cargo.'
              ) : y.next_shift ? (
                'Guard the cargo until the next shift.'
              ) : a?.complete ? (
                'The hull is ready. Add shields and fuel to improve the odds.'
              ) : !has(hull) ? (
                'The last supplies are on the dock. Keep them safe until the crew finishes the hull.'
              ) : (
                'Send a Transport. Cargo stays exposed for at least three hours.'
              )}
            </div>
            {!ended && !y.sons && !y.next_shift && <Hull yard={y} />}
            {has(y.dock) && (
              <div>
                On the dock <Amounts value={y.dock} />
              </div>
            )}
            {has(y.sponsored) && (
              <div>
                Defense supplies <Amounts value={y.sponsored} />
              </div>
            )}
            {y.next_shift && (
              <div>
                Next shift <Timestamp value={y.next_shift} variant="chip" />
              </div>
            )}
            {freight && !raid && !has(needs(y)) && (
              <div>Only the station guns still need supplies.</div>
            )}

            {!ended && (
              <>
                <div className={styles.commands}>
                  {raid && (
                    <Button
                      size="default"
                      disabled={busy}
                      onClick={() => fly('Attack')}
                    >
                      <Swords size={16} aria-hidden /> Plan raid
                    </Button>
                  )}
                  {y.sons && !raid && (
                    <Button
                      variant="primary"
                      onClick={() =>
                        prepareDispatch({
                          origin,
                          coordinates: y.coordinates,
                          mission: 'Espionage',
                          targetKind: 'planet',
                        })
                      }
                      disabled={busy}
                    >
                      <Radar size={16} aria-hidden />
                      Scout station
                    </Button>
                  )}
                  {y.sons ? (
                    <Disclosure summary="Help the crew instead">
                      <div className={styles.commands}>{support}</div>
                    </Disclosure>
                  ) : (
                    support
                  )}
                </div>
                {!y.sons && !y.friend && !y.paused && (
                  <span>Friends can defend the station with a Hold.</span>
                )}
              </>
            )}
            <Latest yard={y} />
            {!ended && !y.sons && y.next_shift && <Hull yard={y} />}
          </div>
          <div className={styles.vessel}>
            <Drydock yard={y} />
            {a && <Odds ark={a} />}
          </div>
        </div>

        {y.battle && (
          <p>
            <PlayerName
              player={y.battle.leader.player}
              fallback={y.battle.leader.name}
            />{' '}
            led the raid <Timestamp value={y.battle.at} defaultView="local" />.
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
          <History yard={y} />
          {a && <Terms ark={a} />}
          {y.bill && (
            <Disclosure summary="Cargo & launch schedule">
              <div className={styles.bill}>
                <Deadlines />
                {(
                  [
                    ...(a ? [['Optional banks', extra] as const] : []),
                    ['On the dock', y.dock],
                    ['Installed', y.installed],
                    ['Full hull cost', y.bill],
                  ] as const
                ).map(([title, value]) => (
                  <div key={title}>
                    <strong>{title}</strong>
                    <Amounts value={value} />
                  </div>
                ))}
                <div>
                  Station defenses · {y.quantity} Rocket Launchers{' '}
                  {y.finishes_at ? (
                    <>
                      {' '}
                      · Last launcher ready <Timestamp value={y.finishes_at} />
                    </>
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
