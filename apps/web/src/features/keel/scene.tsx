import { useState, useRef } from 'react'
import { Button } from '../../ui/button'
import { Link } from '../../ui/link'
import { Disclosure } from '../../ui/disclosure'
import { useGameScreen } from '../../shell/screen-context'
import { routeTarget } from '../../shell/route-target'
import { PlayerName } from '../player-name'
import { CoordinateLink } from '../coordinate-link'
import { MissionScene } from '../salvage/mission-story'
import type { Briefing } from '../salvage/actions'
import { MailProblem, mailCondition } from '../social/mail-problem'
import { definiteMutationResponse } from '../../client-model/command-window'
import { difference, needs, utc, has, type Yard } from './model'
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
function Latest({ yard: y }: { yard: Yard }) {
  const { universeName, body } = useGameScreen()
  const l = y.latest
  if (!l || !body) return null
  const lost = difference(l.accepted, l.used, l.waiting)
  return (
    <div className={styles.line}>
      <Link {...routeTarget(universeName, 'reports', body.id, l.report)}>
        Your dock receipt
      </Link>
      {has(l.used) && (
        <span>
          {l.purpose === 'ark' ? 'Installed' : 'Spent on defenses'}{' '}
          <Amounts value={l.used} />
        </span>
      )}
      {has(l.waiting) && (
        <span>
          On the dock <Amounts value={l.waiting} />
        </span>
      )}
      {has(lost) && (
        <span>
          Stolen <Amounts value={lost} />
        </span>
      )}
      {has(l.returned) && (
        <span>
          Sent back <Amounts value={l.returned} />
        </span>
      )}
    </div>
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
  const lit = y.bill && y.installed.crystal === y.bill.crystal
  const freight = y.open && (has(needs(y)) || has(needs(y, true)))
  const guardFirst = !!y.next_shift || !freight
  const fly = (mission: 'Transport' | 'Hold') =>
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
      holdHours: mission === 'Hold' ? 4 : undefined,
    })
  const transport = (
    <Button
      size="small"
      variant={guardFirst ? 'secondary' : 'primary'}
      disabled={busy}
      onClick={() => fly('Transport')}
    >
      Prepare Transport
    </Button>
  )
  return (
    <MissionScene
      priority={60}
      title={lit ? 'The hull lights are on' : 'Build the ark'}
    >
      <div className={styles.story}>
        <p>
          At Keel Station{' '}
          <CoordinateLink at={y.coordinates} target="planet" inline />, civilian
          crews are building an ark to carry people through the wormhole at 101.
          The probe chart will guide them.
        </p>
        <Latest yard={y} />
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
        {y.next_shift ? (
          <p>
            Send ships on Hold to guard the dock until{' '}
            <strong>{utc(y.next_shift)}</strong>. Only supplies still here at
            the shift go into the hull.
          </p>
        ) : (
          <p>
            {freight
              ? 'Send a Transport. The Sons can raid your cargo until the crew installs it.'
              : !y.open
                ? 'Freight is closed. You can still help guard the station.'
                : 'The crew has enough supplies. Help guard the dock.'}
          </p>
        )}
        <div className={styles.line}>
          {!guardFirst && freight && transport}
          {y.friend ? (
            <Button
              size="small"
              variant={guardFirst ? 'primary' : 'secondary'}
              disabled={busy}
              onClick={() => fly('Hold')}
            >
              Prepare Hold
            </Button>
          ) : y.paused ? (
            <span>The crew has paused friend requests.</span>
          ) : (
            <Friend
              primary={guardFirst}
              key={y.civilian}
              yard={y}
              disabled={busy}
            />
          )}
          {guardFirst && freight && transport}
        </div>
        {!y.friend && !y.paused && (
          <span>
            Once the crew accepts, send ships on Hold to fight beside them.
          </span>
        )}
        {y.bill && (
          <Disclosure summary="Construction bill and dock stock">
            <div className={styles.bill}>
              {(
                [
                  ['Still needed', needs(y)],
                  ['On the dock', y.dock],
                  ['Installed', y.installed],
                  ['Full bill', y.bill],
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
        <Deadlines />
      </div>
    </MissionScene>
  )
}
