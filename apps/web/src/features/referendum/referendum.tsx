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
  deadline,
  decision,
  issued,
  scene,
  type Choice,
  type Reserve,
} from './decision'
import styles from './referendum.module.css'

const labels = {
  council: 'Council',
  independent: 'Independent',
  freight: 'Freight',
  escorts: 'Escorts',
}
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
            {selected === value && <Check size={16} aria-hidden />}{' '}
            {labels[value]}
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
      <span>
        Council {v.council} · Independent {v.independent}
      </span>
      {(v.phase === 'resolution' || v.phase === 'release') && (
        <span>
          Freight {v.freight} · Escorts {v.escorts}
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
          The Sons fear a reply to the wreck’s distress call could lead someone
          home. Civilian crews need ships to move hull plates.
        </div>
        <div>
          <strong>Council</strong> needs a majority of votes cast. A second vote
          sets everyone’s fleet on {deadline(v.end)}. Ties or no votes mean
          freight.
        </div>
        <div>
          <strong>Independent</strong> otherwise. Even on a tie or no votes,
          each captain chooses at close.
        </div>
      </>
    )
  if (v.phase === 'resolution')
    return (
      <div>
        The council won.{' '}
        {scene(v).canDecide &&
          'Even if you sat out or voted against it, you have a say.'}{' '}
        Everyone on the roll gets the winning ships at close. A tie or no votes
        means freight.
      </div>
    )
  if (v.phase === 'claim')
    return (
      <div>
        {v.council === v.independent
          ? v.council
            ? 'The vote was tied.'
            : 'No one voted.'
          : 'The council lost.'}{' '}
        {scene(v).canDecide
          ? 'You can claim your ships now, even if you missed the vote.'
          : 'Each captain controls one share of the reserve.'}
      </div>
    )
  return (
    <div>
      {v.freight === v.escorts
        ? v.freight
          ? 'The council tied. Freight wins by default.'
          : 'No one voted on the second ballot. Freight wins by default.'
        : 'The council’s decision holds for every captain.'}{' '}
      The yard has delivered {v.delivered} of {v.shares} shares.
    </div>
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
          : 'The roll is closed.'}{' '}
        You can still follow the expedition below.
      </div>
    )
  if (mine.delivered && mine.planet)
    return (
      <div>
        <strong>
          {mine.delivered === 'freight'
            ? v.cargos + ' Large Cargos'
            : v.cruisers + ' Cruisers'}{' '}
          delivered to [{mine.coordinates}].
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
        <strong>Your private vote · {labels[recorded]}</strong>{' '}
        {v.phase === 'mandate'
          ? 'Come back at the close to see who decides.'
          : 'The yard will send the winning ships automatically.'}
      </div>
    )
  const allocation = issued(v)
  return allocation ? (
    <div>
      <strong>{labels[allocation]} assigned.</strong> Watch here for your
      docking receipt.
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
      priority={
        submitted === v.phase
          ? Math.max(priority, v.urgent ? 90 : 50)
          : priority
      }
    >
      <div className={styles.scene}>
        <Stakes v={v} />
        {(vote || canDecide) && (
          <div>
            <strong>
              {v.shares * v.cargos} Large Cargos or {v.shares * v.cruisers}{' '}
              Cruisers
            </strong>{' '}
            {v.phase === 'claim' ? 'in the original reserve.' : 'in reserve.'}{' '}
            Each share gives {v.cargos} freighters to haul supplies or{' '}
            {v.cruisers} escorts to guard them.
          </div>
        )}
        <Count v={v} />
        {vote && !v.stopped && (
          <div>
            Voting closes{' '}
            <strong>{deadline(v.phase === 'mandate' ? v.close : v.end)}</strong>
            .
          </div>
        )}
        {canDecide && (
          <>
            <div>
              {vote
                ? 'One final vote per account, including the Sons.'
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
        {v.phase !== 'mandate' && (
          <Disclosure summary="Why we voted">
            The Sons fear a reply to the human distress call on the wreckage
            could lead someone home. The civilian yard needed crews to haul hull
            plates or protect the shipment. The vote decided who could assign
            the spare ships. You still choose where to fly.
            {v.mine?.mandate && (
              <div>Your first vote · {labels[v.mine.mandate]}</div>
            )}
            {v.phase === 'release' && v.mine?.resolution && (
              <div>Your council vote · {labels[v.mine.resolution]}</div>
            )}
          </Disclosure>
        )}
      </div>
    </MissionScene>
  )
}
