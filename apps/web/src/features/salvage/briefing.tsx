import { useContext, useEffect, useRef, useState } from 'react'
import { useStore } from 'zustand'
import { AuthContext } from '../../shell/auth-context'
import { Button } from '../../ui/button'
import { Disclosure } from '../../ui/disclosure'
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
  sendSurvey,
  type Action,
  type Briefing,
} from './actions'
import styles from './briefing.module.css'

export function SalvageBriefing({
  model,
  origin,
}: {
  model: Coordinator
  origin: string
}) {
  const [open, setOpen] = useState(
    () =>
      typeof window !== 'undefined' && window.location.hash === '#salvage-log',
  )
  const auth = useContext(AuthContext)
  const binding = useStore(model.store, (s) => s.binding)
  if (auth?.runtime.status !== 'authenticated' || !binding) return null
  return (
    <Disclosure
      id="salvage-log"
      open={open}
      className={styles.log}
      summary="Salvage log and route chart"
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      {open && (
        <BriefingReader
          key={binding.epoch + binding.player + origin}
          model={model}
          binding={binding}
          csrf={auth.runtime.session.csrf}
          origin={origin}
        />
      )}
    </Disclosure>
  )
}

function BriefingReader({
  model,
  binding,
  csrf,
  origin,
}: {
  model: Coordinator
  binding: Binding
  csrf: string
  origin: string
}) {
  const [data, setData] = useState<Briefing>()
  const [busy, setBusy] = useState(false)
  const held = useRef(false)
  const [notice, setNotice] = useState('')
  const [problem, setProblem] = useState<{ op: string; condition: string }>()
  const [reload, setReload] = useState(0)
  const [departure, setDeparture] = useState<string>()
  const revision = useStore(model.store, (s) => s.view?.viewer_revision)
  const attempt = useStore(model.store, (s) =>
    departure ? s.attempts.get(attemptKey(binding, departure)) : undefined,
  )
  const version = useRef(0)
  useEffect(() => {
    let live = true
    const seq = ++version.current
    if (!held.current)
      void briefing(binding, csrf, { type: 'Briefing' }).then(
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
    if (!data) return
    const timer = setTimeout(
      () => setReload((n) => n + 1),
      data.window_remaining_ms + 100,
    )
    return () => clearTimeout(timer)
  }, [data])
  async function act(action: Action | number) {
    if (held.current) return
    held.current = true
    ++version.current
    setBusy(true)
    setProblem(undefined)
    setNotice('')
    try {
      if (typeof action === 'number') {
        setDeparture(await sendSurvey(model, binding, origin, action))
        setNotice('Probe departure submitted. Track the flight in Fleets.')
      } else {
        const next = await briefing(binding, csrf, action)
        setData(next)
        if (
          action.type === 'Decode' &&
          !next.artifacts.find((a) => a.id === action.artifact)?.used
        )
          setNotice(
            'No loaded tender is available to decode. Your bearing is still aboard.',
          )
        if (action.type === 'ClaimRelief')
          setNotice('Your relief flotilla has arrived.')
      }
    } catch (error) {
      setProblem({
        op: typeof action === 'number' ? 'Survey' : action.type,
        condition: mailCondition(error),
      })
    } finally {
      held.current = false
      setBusy(false)
    }
  }
  return (
    <>
      {data ? (
        <BriefingContents data={data} busy={busy} act={act} />
      ) : (
        !problem && <Text>Reading the salvage log…</Text>
      )}
      {notice && attempt?.status !== 'rejected' && (
        <p role="status">{notice}</p>
      )}
      {attempt?.receipt?.status === 'Rejected' && (
        <div role="alert">
          {dispatchFailure(attempt.receipt.code)}
          <ErrorDetails
            report={'S001_SURVEY_DEPARTURE\n' + attempt.receipt.code}
          />
        </div>
      )}
      {problem && (
        <div role="alert">
          <Text>
            We couldn’t confirm the salvage update. Refresh the log before
            trying again.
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
      )}
    </>
  )
}

export function BriefingContents({
  data,
  busy,
  act,
}: {
  data: Briefing
  busy: boolean
  act: (action: Action | number) => void
}) {
  const angles = [data.first_angle, data.first_angle + 1].filter(
    (angle) => !data.fixes.some((f) => f.angle === angle),
  )
  return (
    <div className={styles.briefing}>
      <section>
        <Heading level={3}>Public salvage fields</Heading>
        {data.field && (
          <Text>
            {data.field_available ? (
              <>
                Starter field{' '}
                <CoordinateLink target="debris" at={data.field} inline />
              </>
            ) : (
              'Starter field cleared'
            )}{' '}
            ·{' '}
            {data.rich_available ? (
              <>
                Rich field{' '}
                <CoordinateLink target="debris" at={data.rich} inline />
              </>
            ) : (
              'Rich field cleared'
            )}
          </Text>
        )}
        {data.relief_open && !data.relief_claimed && (
          <>
            <Text>
              Your relief flotilla carries two recyclers, three probes, two
              small cargos and fuel.
            </Text>
            <Button
              disabled={busy}
              onClick={() => act({ type: 'ClaimRelief' })}
            >
              Claim relief flotilla
            </Button>
          </>
        )}
      </section>
      <section>
        <Heading level={3}>Route chart</Heading>
        <Text>
          {data.fixes.length} of 4 fixes recorded. Each fix adds 2.5 percentage
          points to the crossing odds.
        </Text>
        {data.fixes.map((f) => (
          <Text key={f.angle}>
            Angle {f.angle} · {f.player}
          </Text>
        ))}
        {angles.length > 0 ? (
          <>
            <Text>
              Send one probe to System 101. Its observation is recorded when it
              returns.
            </Text>
            <div className={styles.actions}>
              {angles.map((a) => (
                <Button
                  key={a}
                  size="small"
                  variant="secondary"
                  disabled={busy}
                  onClick={() => act(a)}
                >
                  Probe angle {a}
                </Button>
              ))}
            </div>
          </>
        ) : (
          data.fixes.length < 4 && (
            <Text>
              The next pair of angles opens in{' '}
              {Math.ceil(data.window_remaining_ms / 60000)} minutes.
            </Text>
          )
        )}
      </section>
      {data.artifacts.length > 0 && (
        <section>
          <Heading level={3}>Recovered artifacts</Heading>
          {data.artifacts.map((a) => (
            <div key={a.id} className={styles.artifact}>
              <strong>{artifactNames[a.kind]}</strong>
              {a.used ? (
                <Text>
                  {a.kind === 'tile'
                    ? 'Used on the route chart.'
                    : 'Used to decode a tender flight.'}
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
                  Spend one bearing to locate a loaded tender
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
                    angles.length !== 2 ||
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
          <Heading level={3}>Decoded tender flights</Heading>
          {data.leads.map((lead) => (
            <Text key={lead.arrival + lead.player}>
              {lead.player} decoded a delivery to{' '}
              <CoordinateLink at={lead.coordinates} inline /> · Landing{' '}
              {new Date(lead.arrival)
                .toISOString()
                .slice(0, 19)
                .replace('T', ' ')}{' '}
              UTC
            </Text>
          ))}
        </section>
      )}
    </div>
  )
}
