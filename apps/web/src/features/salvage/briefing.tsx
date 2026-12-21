import { Lighthouse } from '../lighthouse/scene'
import { Timestamp } from '../../ui/timestamp'
import { Campaign } from './campaign'
import { KeelScene } from '../keel/scene'
import { Mobilization } from '../mobilization/scene'
import { Referendum } from '../referendum/referendum'
import { Warfare } from '../warfare/scene'
import { Evidence, Recruitment } from './recruitment'
import { MissionStory } from './mission-story'
import { type ReactNode, useContext, useEffect, useRef, useState } from 'react'
import { useStore } from 'zustand'
import { AuthContext } from '../../shell/auth-context'
import { Button } from '../../ui/button'
import {
  ArrowLeft,
  Orbit,
  PackageOpen,
  Crosshair,
  RadioTower,
} from 'lucide-react'
import { Navigate, useSearch } from '@tanstack/react-router'
import { useGameScreen } from '../../shell/screen-context'
import { galaxyTarget } from '../../shell/galaxy-location'
import { Link } from '../../ui/link'
import { missionEntry } from './entry'
import { missionHash } from './log-link'
import { Disclosure } from '../../ui/disclosure'
import { LoadingRegion } from '../../ui/loading-region'
import { probeAvailability } from '../../client-model/galaxy-fleets'
import { activeGameplayBanUntil } from '../../client-model/game-projection'
import { fleetSummaryRows } from '../command-hud/fleet-summary'
import { SupporterIdentity } from '../supporter-identity'
import { useOpening } from '../opening/use-opening'
import { Fields } from './fields'
import { RouteChart } from './route-chart'
import { surveyChart } from './survey'
import { Heading, Text } from '../../ui/typography'
import { ErrorDetails } from '../../ui/error-details'
import type { Coordinator } from '../../client-model/coordinator'
import { attemptKey, type Binding } from '../../client-model/commands'
import { dispatchFailure } from '../../client-model/dispatch-validation'
import { mailCondition } from '../social/mail-problem'
import { CoordinateLink } from '../coordinate-link'
import {
  artifactNames,
  briefing,
  readBriefing,
  sendSurvey,
  type Action,
  type Briefing,
} from './actions'
import styles from './briefing.module.css'

export function SalvageBriefing({ origin }: { origin: string }) {
  const { model, universeName: universe } = useGameScreen()
  const auth = useContext(AuthContext)
  const binding = useStore(model.store, (s) => s.binding)
  const { galaxy, system } = useSearch({ strict: false })
  // A bookmark is a request to read the log, never a visit to the wormhole.
  const opening = useOpening(
    binding,
    model.settings?.systems_per_galaxy === 100,
    false,
  )
  if (auth?.runtime.status !== 'authenticated' || !binding) return null
  const entry = missionEntry(
    opening,
    { galaxy, system },
    model.settings?.systems_per_galaxy,
  )
  const returnTo = galaxyTarget(universe, origin, entry.returnMap)
  if (entry.mode === 'checking')
    return <LoadingRegion loading label="Checking the expedition…" />
  if (entry.mode === 'retry')
    return (
      <div role="alert" className={styles.content}>
        <Text>
          We couldn’t check the expedition. Your bookmark is still here.
        </Text>
        <div className={styles.actions}>
          <Button onClick={opening.retry} size="small">
            Retry status
          </Button>
          <Link {...returnTo}>Back to Galaxy</Link>
        </div>
        {opening.failure && <ErrorDetails report={opening.failure.report} />}
      </div>
    )
  if (entry.mode === 'map') return <Navigate {...returnTo} replace />
  return (
    <section
      id={missionHash}
      tabIndex={-1}
      className={styles.log}
      aria-label="System 101 mission log"
    >
      <div className={styles.nav}>
        <Link {...returnTo}>
          <ArrowLeft size={16} aria-hidden /> Galaxy
        </Link>
        <Link {...galaxyTarget(universe, origin, { galaxy: 1, system: 101 })}>
          <Orbit size={16} aria-hidden /> View wormhole
        </Link>
      </div>
      <BriefingReader
        key={binding.epoch + binding.player + origin}
        model={model}
        binding={binding}
        origin={origin}
        universe={universe}
        returnTo={returnTo}
        csrf={auth.runtime.session.csrf}
      />
    </section>
  )
}

function BriefingReader({
  model,
  binding,
  csrf,
  origin,
  universe,
  returnTo,
}: {
  returnTo: ReturnType<typeof galaxyTarget>
  model: Coordinator
  origin: string
  universe: string
  binding: Binding
  csrf: string
}) {
  const [data, setData] = useState<Briefing | null>()
  const [pending, setPending] = useState<Action['type'] | 'Survey'>()
  const busy = !!pending
  const held = useRef(false)
  const [notice, setNotice] = useState('')
  const [problem, setProblem] = useState<{ op: string; condition: string }>()
  const [reload, setReload] = useState(0)
  const [departure, setDeparture] = useState<string>()
  const state = useStore(model.store)
  const revision = state.view?.viewer_revision
  const readOnly = activeGameplayBanUntil(state) !== null
  const attempt = departure
    ? state.attempts.get(attemptKey(binding, departure))
    : undefined
  const version = useRef(0)
  useEffect(() => {
    let live = true
    const seq = ++version.current
    if (!held.current)
      void readBriefing(binding, csrf).then(
        (result) => {
          if (live && seq === version.current) {
            setData(result)
            setProblem(undefined)
          }
        },
        (error) => {
          if (live && seq === version.current)
            setProblem({ op: 'Briefing', condition: mailCondition(error) })
        },
      )
    return () => {
      live = false
    }
  }, [binding, csrf, revision, reload])
  useEffect(() => {
    if (!data || problem || busy) return
    const timer = setTimeout(
      () => setReload((n) => n + 1),
      Math.min(data.window_remaining_ms + 100, 30_000),
    )
    return () => clearTimeout(timer)
  }, [data, problem, busy])
  async function act(action: Action | number) {
    if (held.current) return
    held.current = true
    ++version.current
    setPending(typeof action === 'number' ? 'Survey' : action.type)
    setProblem(undefined)
    setNotice('')
    setDeparture(undefined)
    try {
      if (typeof action === 'number') {
        setDeparture(await sendSurvey(model, binding, origin, action))
        setReload((n) => n + 1)
      } else {
        const next = await briefing(binding, csrf, action)
        setData(next)
        if (
          action.type === 'Decode' &&
          !next.artifacts.find((a) => a.id === action.artifact)?.used
        )
          setNotice(
            'No new supply ship is in flight. You still have your bearing.',
          )
        if (action.type === 'ClaimRelief')
          setNotice('Your relief ships have arrived at your first planet.')
      }
    } catch (error) {
      setProblem({
        op:
          typeof action === 'number'
            ? 'Survey'
            : action.type === 'Referendum'
              ? 'Referendum_' + action.round
              : action.type,
        condition: mailCondition(error),
      })
    } finally {
      held.current = false
      setPending(undefined)
    }
  }
  if (data === null) return <Navigate {...returnTo} replace />
  const atYard = problem?.op === 'Mobilize' && !!data?.mobilization
  const atDecision = problem?.op === 'DeclineInvitation' && !!data?.recruitment
  const atBallot =
    problem && problem.op.startsWith('Referendum_') && !!data?.referendum
  const failure = problem && (
    <div role="alert" className={styles.failure}>
      <Text>
        {atYard
          ? 'We couldn’t confirm the installation. Refresh the log to check your planet and paid work.'
          : problem.op === 'DeclineInvitation'
            ? 'We couldn’t confirm your decision. Refresh the log to check your invitation.'
            : 'We couldn’t confirm the mission update. Refresh the log before trying again.'}
      </Text>
      <Button
        variant="secondary"
        size="small"
        onClick={() => setReload((n) => n + 1)}
      >
        Refresh log
      </Button>
      <ErrorDetails
        report={[
          'S001_SALVAGE_' + problem.op,
          problem.op,
          problem.condition,
          import.meta.env.ORBIT_CLIENT_BUILD || 'development',
        ].join('\n')}
      />
    </div>
  )
  return (
    <div className={styles.content}>
      {!atDecision && !atYard && !atBallot && failure}
      {notice && <p role="status">{notice}</p>}
      <LoadingRegion
        className={styles.region}
        loading={!data && !problem}
        label="Reading the salvage log…"
      >
        {data && (
          <BriefingContents
            yardProblem={atYard ? failure : null}
            installing={pending === 'Mobilize'}
            ballotProblem={
              atBallot
                ? { ...problem, retry: () => setReload((n) => n + 1) }
                : undefined
            }
            binding={binding}
            csrf={csrf}
            data={data}
            declining={pending === 'DeclineInvitation'}
            declineProblem={atDecision ? failure : null}
            busy={busy || readOnly || !!problem}
            act={act}
            chart={surveyChart(data, fleetSummaryRows(state))}
            blocker={
              readOnly
                ? 'Gameplay is paused.'
                : probeAvailability(state, origin)
            }
            universe={universe}
            origin={origin}
          />
        )}
      </LoadingRegion>
      {attempt?.receipt?.status === 'Rejected' && (
        <div role="alert">
          {dispatchFailure(attempt.receipt.code)}
          <ErrorDetails
            report={'S001_SURVEY_DEPARTURE\n' + attempt.receipt.code}
          />
        </div>
      )}
    </div>
  )
}

function showObjective(id: string) {
  const objective = document.getElementById(id)
  objective?.focus({ preventScroll: true })
  objective?.scrollIntoView({ block: 'start' })
}

function BriefingContents(props: {
  yardProblem: ReactNode
  installing: boolean
  declining: boolean
  declineProblem: ReactNode
  ballotProblem?: { op: string; condition: string; retry: () => void }
  universe: string
  origin: string
  binding: Binding
  csrf: string
  data: Briefing
  busy: boolean
  act: (action: Action | number) => void
  chart: ReturnType<typeof surveyChart>
  blocker: string | null
}) {
  const { data, busy, act, universe, origin, chart, blocker } = props
  return (
    <>
      <Campaign data={data} />
      <MissionStory>
        <Lighthouse {...props} />
        <KeelScene {...props} />
        <Referendum {...props} />
        <Warfare {...props} />
        <Recruitment
          {...props}
          showChart={() => showObjective('survey-chart')}
        />
        <Mobilization {...props} />
      </MissionStory>
      {data.recruitment && (
        <div className={styles.catchup}>
          <Evidence data={data} />
        </div>
      )}
      <nav className={styles.jump} aria-label="Mission objectives">
        <Button
          variant="ghost"
          size="small"
          onClick={() => showObjective('salvage-fields')}
        >
          <Crosshair size={16} aria-hidden /> Salvage<span>&amp; hunt</span>
        </Button>
        <Button
          variant="ghost"
          size="small"
          onClick={() => showObjective('survey-chart')}
        >
          <RadioTower size={16} aria-hidden /> Chart · {chart.recorded}/4
        </Button>
      </nav>
      {data.relief_open && !data.relief_claimed && (
        <div className={styles.relief}>
          <PackageOpen size={24} aria-hidden />
          <div>
            <strong>Relief fleet ready</strong>
            <p>
              Claim 2 recyclers, 3 probes, 2 small cargos and fuel at your first
              planet.
            </p>
          </div>
          <Button
            variant={data.recruitment ? 'secondary' : 'primary'}
            size="small"
            disabled={busy}
            onClick={() => act({ type: 'ClaimRelief' })}
          >
            Claim relief fleet
          </Button>
        </div>
      )}
      <div className={styles.missions}>
        <Fields data={data} />
        <RouteChart
          chart={chart}
          data={data}
          busy={busy}
          blocker={blocker}
          launch={act}
          universe={universe}
          origin={origin}
        />
      </div>
      <div className={styles.extras}>
        {data.artifacts.length > 0 && (
          <section>
            <Heading level={3}>Your recovered artifacts</Heading>
            {data.artifacts.map((a) => (
              <div key={a.id} className={styles.artifact}>
                <strong>{artifactNames[a.kind]}</strong>
                {a.kind === 'tile' &&
                  !a.used &&
                  !a.flying &&
                  !a.mounted &&
                  chart.current.length !== 2 && (
                    <p>
                      One tile lets one probe map two angles. Both must be open
                      and unmapped.
                    </p>
                  )}
                {a.used ? (
                  <Text>
                    {a.kind === 'tile'
                      ? 'Used on the route chart.'
                      : 'Used to locate a supply ship.'}
                  </Text>
                ) : a.flying ? (
                  <Text>Aboard a survey probe.</Text>
                ) : a.kind === 'reel' ? (
                  <Text>Stored for repairs.</Text>
                ) : a.kind === 'bearing' ? (
                  <Button
                    size="small"
                    variant="secondary"
                    disabled={busy}
                    onClick={() => act({ type: 'Decode', artifact: a.id })}
                  >
                    Use bearing to locate a supply ship
                  </Button>
                ) : a.mounted ? (
                  <Button
                    size="small"
                    variant="secondary"
                    disabled={busy}
                    onClick={() => act({ type: 'Unmount', artifact: a.id })}
                  >
                    Remove tile from next probe
                  </Button>
                ) : (
                  <Button
                    size="small"
                    variant="secondary"
                    disabled={
                      busy ||
                      chart.current.length !== 2 ||
                      data.artifacts.some((a) => a.mounted)
                    }
                    onClick={() => act({ type: 'Mount', artifact: a.id })}
                  >
                    Mount one tile to chart both angles
                  </Button>
                )}
              </div>
            ))}
          </section>
        )}
        {data.leads.length > 0 && (
          <section>
            <Heading level={3}>Sons supply flights</Heading>
            <p>
              Captains share these routes.{' '}
              {data.recruitment?.membership === 'sons'
                ? 'Guard the destination until the shipment arrives.'
                : 'Scout the destination before raiding.'}{' '}
              Ships can be recalled.
            </p>
            {data.leads.map((lead) => (
              <Text key={lead.arrival + lead.player}>
                <SupporterIdentity name={lead.player} /> decoded a delivery to{' '}
                <CoordinateLink at={lead.coordinates} inline /> · Scheduled
                arrival <Timestamp value={lead.arrival} />
              </Text>
            ))}
          </section>
        )}
      </div>
      <Disclosure
        className={styles.guide}
        summary="Field guide · How the expedition works"
      >
        <p>
          <strong>What comes through?</strong> For the first seven days, new
          wreckage appears daily near active empires. Rich fields start with
          five times the resources of starter fields. Anyone can collect them.
        </p>
        <p>
          <strong>Who are the Sons?</strong> Their crews mark wrecks with claim
          buoys. Your first successful starter harvest reveals a station.{' '}
          {data.recruitment?.membership === 'sons'
            ? 'You can help guard it.'
            : 'Scout it, check the defenders in your espionage report and decide whether to risk a raid.'}
        </p>
        <p>
          <strong>What can I find?</strong> Your first haul from each field has
          a chance to bring back an artifact. A ceramic tile can map two angles
          with one probe. A navigation bearing can reveal a supply flight to all
          captains. Keep copper reels for repairs.
        </p>
        <p>
          <strong>What does a survey do?</strong> Probes observe the entrance
          from four angles. Two are open at a time, alternating every 30
          minutes. The first probe back from each new angle improves the odds
          for everyone. Mapping the route does not send your fleet through.
        </p>
      </Disclosure>
    </>
  )
}
