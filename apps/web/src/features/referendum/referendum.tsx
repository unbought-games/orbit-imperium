import { Timestamp } from '../../ui/timestamp'
import { Check } from 'lucide-react'
import { ErrorDetails } from '../../ui/error-details'
import { useState } from 'react'
import { Button } from '../../ui/button'
import { Disclosure } from '../../ui/disclosure'
import { Link } from '../../ui/link'
import { routeTarget } from '../../shell/route-target'
import { MissionScene } from '../salvage/mission-story'
import type { Action, Briefing } from '../salvage/actions'
import {
  choiceLabel,
  councilChoice,
  deadline,
  decision,
  issued,
  scene,
  type Choice,
  type Reserve,
} from './decision'
import styles from './referendum.module.css'

const mandate = ['council', 'independent'] as const
const reserve = ['freight', 'escorts'] as const

function Ballot({
  v,
  busy,
  act,
}: {
  v: Reserve
  busy: boolean
  act: (a: Action) => void
}) {
  const [selected, setSelected] = useState<Choice>()
  const action = decision(v.phase, selected)
  const options = v.phase === 'mandate' ? mandate : reserve
  const claim = v.phase === 'claim'
  return (
    <div className={styles.ballot}>
      <div
        role="group"
        aria-label={claim ? 'Your share' : 'Private ballot'}
        className={styles.options}
      >
        {options.map((value) => (
          <Button
            key={value}
            variant="secondary"
            disabled={busy}
            aria-pressed={selected === value}
            onClick={() => setSelected(value)}
          >
            {selected === value && <Check size={16} aria-hidden />}
            {choiceLabel(v, value)}
          </Button>
        ))}
      </div>
      <Button disabled={busy || !action} onClick={() => action && act(action)}>
        {claim ? 'Claim ships' : 'Cast private vote'}
      </Button>
    </div>
  )
}

function Count({ v }: { v: Reserve }) {
  return (
    <div className={styles.count}>
      {v.phase === 'resolution' || v.phase === 'release' ? (
        <span>
          Votes · Large Cargos {v.freight} · Cruisers {v.escorts}
        </span>
      ) : (
        <span>
          Votes · Council {v.council} · Independent {v.independent}
        </span>
      )}
    </div>
  )
}

function Stakes({ v }: { v: Reserve }) {
  if (v.phase === 'mandate')
    return (
      <>
        <div>
          The civilian shipyard is giving each eligible captain{' '}
          <strong>{choiceLabel(v, 'freight')}</strong> or{' '}
          <strong>{choiceLabel(v, 'escorts')}</strong>, even if they skip the
          vote.
        </div>
        <strong>Who decides which ships you get?</strong>
        <div className={styles.sides}>
          <div>
            <strong>Council · We decide together</strong>We vote again for 24
            hours. Everyone automatically gets the ships that win.
          </div>
          <div>
            <strong>Independent · You decide for yourself</strong>
            When this vote closes, come back here to choose and claim your
            ships.
          </div>
        </div>
        <div>
          Council needs more than half the votes cast. A tie or no votes means
          Independent.
        </div>
      </>
    )
  if (v.phase === 'resolution')
    return (
      <div>
        Council won the first vote. Now every eligible captain can vote on which
        ships everyone gets, even if they skipped the first vote. The shipyard
        delivers the winning ships automatically. If the vote is tied or nobody
        votes, everyone gets {choiceLabel(v, 'freight')}.
      </div>
    )
  if (v.phase === 'claim')
    return (
      <div>
        {v.council === v.independent
          ? v.council
            ? 'The first vote was tied.'
            : 'No one voted.'
          : 'Independent won.'}{' '}
        {scene(v).canDecide
          ? 'Choose your own ships now, even if you skipped the vote.'
          : 'Each eligible captain chooses their own ships.'}
      </div>
    )
  return (
    <div>
      {v.freight === v.escorts
        ? v.freight
          ? 'The second vote was tied.'
          : 'No one voted in the second round.'
        : 'The second vote is over.'}{' '}
      Every eligible captain gets {choiceLabel(v, councilChoice(v))}. The
      shipyard has delivered ships to {v.delivered} of {v.shares} captains.
    </div>
  )
}

function Shipyard({ v }: { v: Reserve }) {
  return (
    <Disclosure summary="Where do these ships come from?">
      <div className={styles.background}>
        <div>
          The civilian shipyard set aside extra ships for this expedition. Those
          are the reserves. You keep your fleet and command any new ships you
          receive. Players who joined the Sons get the same offer.
        </div>
        <div>
          With {v.shares} eligible captains, the shipyard can supply{' '}
          {v.shares * v.cargos} Large Cargos if everyone takes cargo ships, or{' '}
          {v.shares * v.cruisers} Cruisers if everyone takes escorts. Those are
          totals for all of Andromeda.
        </div>
        <div>
          The Sons found a human distress call in the wreckage. They fear a
          reply could reveal our location. Tern’s crews need to move hull
          plates. Large Cargos can haul them. Cruisers can guard the convoy.
        </div>
        {v.phase === 'mandate' && (
          <div>
            If Council wins, the second vote closes{' '}
            <Timestamp value={v.end} defaultView="local" />. A tie or no votes
            in that round gives everyone {choiceLabel(v, 'freight')}.
          </div>
        )}
        {(v.phase === 'resolution' || v.phase === 'release') && (
          <div>
            First vote · Council {v.council} · Independent {v.independent}
          </div>
        )}
        {v.phase !== 'mandate' && v.mine?.mandate && (
          <div>Your first vote · {choiceLabel(v, v.mine.mandate)}</div>
        )}
        {v.phase === 'release' && v.mine?.resolution && (
          <div>Your second vote · {choiceLabel(v, v.mine.resolution)}</div>
        )}
      </div>
    </Disclosure>
  )
}

function Receipt({ v, universe }: { v: Reserve; universe: string }) {
  const mine = v.mine
  const { recorded, vote } = scene(v)
  if (!mine)
    return (
      <div>
        {v.phase === 'mandate'
          ? 'No ballot is available for this account.'
          : 'This account isn’t eligible for ships.'}{' '}
        You can still follow the expedition below.
      </div>
    )
  if (mine.delivered && mine.planet)
    return (
      <div>
        <strong>
          {choiceLabel(v, mine.delivered)} delivered to [{mine.coordinates}].
        </strong>
        <br />
        <Link {...routeTarget(universe, 'dispatch', mine.planet)}>
          Open Dispatch
        </Link>
      </div>
    )
  if (v.stopped)
    return <div>The yard has paused new orders. Recorded choices stand.</div>
  if (vote && recorded)
    return (
      <div>
        <strong>Your private vote · {choiceLabel(v, recorded)}</strong>{' '}
        {v.phase === 'mandate'
          ? 'Come back at the close to see who decides.'
          : 'The yard will send the winning ships automatically.'}
      </div>
    )
  const allocation = issued(v)
  return allocation ? (
    <div>
      <strong>{choiceLabel(v, allocation)} assigned.</strong> Watch here for
      your docking receipt.
    </div>
  ) : null
}

type BallotProblem = { op: string; condition: string; retry: () => void }
function focusRecovery(button: HTMLButtonElement | null) {
  if (!button) return
  button.focus({ preventScroll: true })
  button.scrollIntoView({ block: 'center' })
}

function Recovery({ problem }: { problem: BallotProblem }) {
  return (
    <div role="alert" className={styles.failure}>
      <div>
        We couldn’t confirm your choice. Refresh to check your receipt before
        trying again.
      </div>
      <Button
        ref={focusRecovery}
        size="small"
        variant="secondary"
        onClick={problem.retry}
      >
        Refresh ballot
      </Button>
      <ErrorDetails
        report={[
          'S001_RESERVE_DECISION',
          problem.op,
          problem.condition,
          import.meta.env.ORBIT_CLIENT_BUILD || 'development',
        ].join('\n')}
      />
    </div>
  )
}

export function Referendum({
  ballotProblem,
  data,
  busy,
  act,
  universe,
}: {
  ballotProblem?: BallotProblem
  data: Briefing
  busy: boolean
  act: (a: Action) => void
  universe: string
}) {
  const [submitted, setSubmitted] = useState<Reserve['phase']>()
  const v = data.referendum
  if (!v) return null
  const { title, priority, vote, canDecide } = scene(v)
  return (
    <MissionScene
      title={title}
      art="cruiser"
      when={vote && !v.stopped ? deadline(v) : undefined}
      summary={
        vote && !v.stopped
          ? canDecide
            ? 'Cast your vote · Closes'
            : 'Voting closes'
          : canDecide
            ? 'Claim your share'
            : undefined
      }
      priority={
        submitted === v.phase
          ? Math.max(priority, v.urgent ? 90 : 50)
          : priority
      }
    >
      <div className={styles.scene}>
        <Stakes v={v} />
        {vote && !v.stopped && (
          <div>
            Voting closes{' '}
            <strong>
              <Timestamp value={deadline(v)} />
            </strong>
            .
          </div>
        )}
        {canDecide && (
          <>
            <div>
              {vote
                ? 'One vote per account. Your vote is final.'
                : 'Your choice is final.'}
            </div>
            <Ballot
              key={v.phase}
              v={v}
              busy={busy}
              act={(a) => {
                setSubmitted(v.phase)
                act(a)
              }}
            />
          </>
        )}
        {ballotProblem && <Recovery problem={ballotProblem} />}
        {canDecide && (
          <div className={styles.destination}>
            Ships go to your first planet in coordinate order. You choose where
            to fly.
          </div>
        )}
        <div role="status">
          <Receipt v={v} universe={universe} />
        </div>
        <Count v={v} />
        <Shipyard v={v} />
      </div>
    </MissionScene>
  )
}
