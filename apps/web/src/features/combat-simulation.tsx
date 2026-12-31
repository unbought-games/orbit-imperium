import {
  battleFields,
  battleSimulation,
  unsupportedBattleForce,
  type Battle,
} from './battle-simulation'
import { BattleContext } from './battle-context'
import { ErrorDetails } from '../ui/error-details'
import { ReportActionLabel } from './report-reader-actions'
import { SimulationDisclosure } from './simulation-disclosure'
import {
  allyLabel,
  allyFields,
  withSimulationAllies,
} from './simulation-allies'
import { useEffect, useRef, useState, useMemo } from 'react'
import { Swords, ScanEye, X } from 'lucide-react'
import { createPortal } from 'react-dom'
import { useStore } from 'zustand'
import type { Coordinator } from '../client-model/coordinator'
import { Link } from '../ui/link'
import { routeTarget } from '../shell/route-target'
import { SimulationLocation } from './simulation-location'
import { Button } from '../ui/button'
import { bodyName, coordinates } from '../ui/format'
import { useGameScreen } from '../shell/screen-context'
import { ownedDefenderImport } from './simulation-import'
import { SimulationFields } from './simulation-fields'
import { simulationUnitOutcomes } from './simulation-unit-outcomes'
import { SimulationFlight } from './simulation-flight'
import { SimulationPlanning } from './combat-simulation-planning'
import {
  simulationFields,
  blankSimulationEdits,
  simulationInputs,
  simulationSummary,
  unsupportedReportUnits,
  type Espionage,
  type MoonTarget,
  type SimulationResponse,
} from './combat-simulation-model'
import { useCombatSimulation } from './use-combat-simulation'
import { reportAge } from './report-preview'
import { currentServerTime } from '../client-model/game-projection'
import styles from './combat-simulation.module.css'
const sideNames = { attacker: 'Attacker', defender: 'Defender' }

function SimulationOutcomes({ result }: { result: SimulationResponse }) {
  const { victories, defeats, draws } = simulationSummary(result)
  return (
    <div className={styles.outcomes}>
      <p className={styles.win}>
        <strong>{victories}</strong> Attacker {victories === 1 ? 'win' : 'wins'}
      </p>
      <p className={styles.loss}>
        <strong>{defeats}</strong> Defender {defeats === 1 ? 'win' : 'wins'}
      </p>
      <p>
        <strong>{draws}</strong> {draws === 1 ? 'Draw' : 'Draws'}
      </p>
    </div>
  )
}

export function ReportSimulation({
  model,
  report,
  reportId,
}: {
  model: Coordinator
  report: Espionage | Battle
  reportId: string
}) {
  const [open, setOpen] = useState(false)
  const trigger = useRef<HTMLButtonElement>(null)
  function close() {
    setOpen(false)
    requestAnimationFrame(() => trigger.current?.focus())
  }
  return (
    <>
      <Button
        variant="ghost"
        size={report.kind === 'Combat' ? 'default' : 'icon-large'}
        ref={trigger}
        aria-label="Simulate combat"
        title="Simulate combat"
        onClick={() => setOpen(true)}
      >
        <Swords size={16} aria-hidden="true" />
        {report.kind === 'Combat' ? (
          'Simulate combat'
        ) : (
          <ReportActionLabel>Simulate combat</ReportActionLabel>
        )}
      </Button>
      {open && (
        <SimulationDialog
          model={model}
          report={report}
          reportId={reportId}
          onClose={close}
        />
      )}
    </>
  )
}
function SimulationDialog({
  model,
  report,
  reportId,
  onClose,
}: {
  model: Coordinator
  report: Espionage | Battle
  reportId: string
  onClose: () => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const element = dialog.current!
    element.showModal()
    return () => element.close()
  }, [])
  return createPortal(
    <dialog
      ref={dialog}
      className={styles.dialog}
      aria-labelledby="simulation-title"
      onCancel={onClose}
    >
      <header
        className={report.kind === 'Combat' ? styles.battleHeader : undefined}
      >
        <h2 id="simulation-title">Combat simulation</h2>
        <Button variant="secondary" onClick={onClose}>
          Close
        </Button>
      </header>
      <SimulationSession
        model={model}
        report={report}
        reportId={reportId}
        onClose={onClose}
      />
    </dialog>,
    document.body,
  )
}

export function CombatSimulator() {
  const { model } = useGameScreen()
  return <SimulationSession model={model} />
}

function SimulationSession(props: {
  model: Coordinator
  report?: Espionage | Battle
  reportId?: string
  onClose?: () => void
}) {
  const view = useStore(props.model.store, (s) => s.view)
  const binding = useStore(props.model.store, (s) => s.binding)
  // Changing identity or rules remounts the draft, so no previous-account results survive.
  return (
    <SimulationForm
      key={JSON.stringify([binding, view?.profile_hash])}
      {...props}
    />
  )
}
function SimulationForm({
  model,
  report,
  reportId,
  onClose,
}: {
  model: Coordinator
  report?: Espionage | Battle
  reportId?: string
  onClose?: () => void
}) {
  const view = useStore(model.store, (s) => s.view)
  const now = useStore(model.store, currentServerTime)
  const { body, universeName } = useGameScreen()
  const [reportAttached, setReportAttached] = useState(true)
  const activeReport =
    reportAttached && report?.kind === 'Espionage' ? report : undefined
  const viewer = view?.binding.player
  const battle = useMemo(
    () =>
      report?.kind === 'Combat' && viewer
        ? battleSimulation(report, viewer)
        : undefined,
    [report, viewer],
  )
  const stale = useStore(model.store, (s) => s.stale)
  const [includeShips, setIncludeShips] = useState(false)
  const [moonTarget, setMoonTarget] = useState<MoonTarget>(
    (activeReport?.target.kind ?? battle?.targetKind) === 'Moon'
      ? 'Moon'
      : 'Unknown',
  )
  const scope = JSON.stringify([
    activeReport,
    view?.research,
    view?.profile_hash,
  ])
  const {
    allies,
    addAlly,
    removeAlly,
    edits,
    defenderSource,
    replaceDefender,
    result,
    error,
    running,
    edit,
    run,
  } = useCombatSimulation(model, scope, battle?.allies)
  const results = useRef<HTMLElement>(null)
  useEffect(() => {
    if (battle && result) results.current?.scrollIntoView({ block: 'nearest' })
  }, [battle, result])
  const defenderReport = defenderSource ? undefined : activeReport
  const baseFields = simulationFields(
    defenderReport,
    view?.catalog ?? [],
    view?.research ?? [],
    battle && (!battle.attacking || stale) ? undefined : body?.inventories,
  ).map((field) =>
    defenderSource && field.side === 'defender'
      ? { ...field, source: 'Imported plan' as const }
      : field,
  )
  const fields = battle ? battleFields(baseFields, battle) : baseFields
  const worldImport = ownedDefenderImport(view, body?.id, includeShips, stale)
  const prepared = withSimulationAllies(
    simulationInputs(fields, edits, defenderReport?.resources),
    fields,
    allies,
    edits,
  )
  if (
    battle &&
    report?.kind === 'Combat' &&
    (unsupportedBattleForce(
      battle.attacker,
      fields.filter((f) => f.side === 'attacker'),
    ) ||
      unsupportedBattleForce(
        battle.defender,
        fields.filter((f) => f.side === 'defender'),
      ))
  ) {
    return (
      <div className={styles.content}>
        <BattleContext
          battle={battle}
          report={report}
          now={now}
          hasAllies={false}
        />
        <p role="status">
          Some units in this report are unavailable under the current rules.
          Start with a blank plan to choose replacements.
        </p>
        <Link {...routeTarget(universeName, 'combat-simulator', body?.id)}>
          Start a manual simulation
        </Link>
      </div>
    )
  }
  const unsupported = defenderReport
    ? unsupportedReportUnits(defenderReport, fields)
    : []
  return (
    <div className={styles.content}>
      {battle && report?.kind === 'Combat' && (
        <BattleContext
          battle={battle}
          report={report}
          now={now}
          hasAllies={allies.length > 0}
        />
      )}
      {activeReport && (
        <div
          className={styles.matchup}
          data-paired={body && view ? '' : undefined}
        >
          {body && view && (
            <>
              <SimulationLocation
                body={body}
                owner={view.binding.player}
                owned
                label="Origin"
                featured
              />
              <span className={styles.versus} role="img" aria-label="versus">
                VS
              </span>
            </>
          )}
          <SimulationLocation
            body={{
              id: activeReport.target.body,
              name: activeReport.target.name ?? undefined,
              kind: activeReport.target.kind,
              coordinates: activeReport.target.coordinates,
            }}
            owner={activeReport.target.owner}
            label="Target"
            featured
          />
          <div className={styles.reportLink}>
            <ScanEye size={16} aria-hidden="true" />
            <Link
              {...routeTarget(universeName, 'reports', body?.id, reportId)}
              onClick={onClose}
            >
              Espionage report ·{' '}
              <time
                dateTime={new Date(activeReport.observed_at).toISOString()}
                title={new Date(activeReport.observed_at).toLocaleString()}
              >
                {reportAge(activeReport.observed_at, now)}
              </time>
            </Link>
            <Button
              type="button"
              variant="ghost"
              size="icon-touch"
              aria-label="Clear espionage report"
              title="Keep entered fleets and clear report context"
              onClick={() => {
                replaceDefender(
                  Object.fromEntries(
                    fields
                      .filter((field) => field.side === 'defender')
                      .map((field) => [
                        field.key,
                        edits[field.key] ?? field.value ?? '0',
                      ]),
                  ),
                  defenderSource,
                )
                setReportAttached(false)
                if (!defenderSource) setMoonTarget('Unknown')
              }}
            >
              <X size={16} aria-hidden="true" />
            </Button>
          </div>
        </div>
      )}
      <form
        onSubmit={(event) => {
          event.preventDefault()
          edit(
            blankSimulationEdits(
              [
                ...fields,
                ...allies.flatMap((ally) => allyFields(fields, ally)),
              ],
              edits,
            ),
          )
          if (prepared.inputs && !unsupported.length) void run(prepared.inputs)
        }}
      >
        {!battle && (
          <div className={styles.setupContext}>
            {!activeReport && body && view && (
              <SimulationLocation
                body={body}
                owner={view.binding.player}
                owned
                label="Origin"
              />
            )}
            <SimulationDisclosure
              section="import-defender"
              initiallyOpen={false}
              className={styles.importDisclosure}
              summary={`Use my ${body?.kind === 'Moon' ? 'moon' : 'planet'} as defender`}
            >
              <div className={styles.importControls}>
                <p>
                  Load{' '}
                  {body
                    ? `${bodyName(body)} ${coordinates(body)}`
                    : 'your selected world'}{' '}
                  as defender. Replaces this defender’s research, defenses and
                  ships. Attacker and allied fleets stay as entered.
                </p>
                <label>
                  <input
                    type="checkbox"
                    checked={includeShips}
                    onChange={(event) => setIncludeShips(event.target.checked)}
                  />{' '}
                  Include stationed ships
                </label>
                <Button
                  type="button"
                  variant="secondary"
                  disabled={!worldImport.values}
                  onClick={() => {
                    if (worldImport.values) {
                      replaceDefender(worldImport.values, worldImport.source)
                      setMoonTarget(worldImport.moonTarget)
                    }
                  }}
                >
                  Replace defender from current{' '}
                  {body?.kind === 'Moon' ? 'moon' : 'planet'}
                </Button>
                <small>
                  Without stationed ships, all defender ship counts are set to
                  zero.
                </small>
                {defenderSource && (
                  <p role="status">
                    Defender imported from {defenderSource}. Values stay as
                    entered until you replace them.
                  </p>
                )}
                {worldImport.error && <p>{worldImport.error}</p>}
                {activeReport && defenderSource && (
                  <Button
                    type="button"
                    variant="ghost"
                    onClick={() => {
                      replaceDefender({}, null)
                      setMoonTarget(
                        activeReport?.target.kind === 'Moon'
                          ? 'Moon'
                          : 'Unknown',
                      )
                    }}
                  >
                    Replace defender from report
                  </Button>
                )}
              </div>
            </SimulationDisclosure>
          </div>
        )}
        <div className={styles.sides}>
          {(['attacker', 'defender'] as const).map((side) => (
            <fieldset key={side} disabled={running}>
              <legend>{sideNames[side]}</legend>
              <SimulationFields
                key={`${side}-${defenderReport ? 'report' : 'manual'}`}
                fields={fields.filter((f) => f.side === side)}
                edits={edits}
                edit={edit}
                outcomes={simulationUnitOutcomes(result, prepared.inputs, side)}
              />
            </fieldset>
          ))}
        </div>
        {allies.map((ally, index) => (
          <fieldset
            className={styles.contingent}
            key={ally.id}
            disabled={running}
          >
            <legend>{allyLabel(ally, index)}</legend>
            <p>
              {ally.force
                ? 'Check whether this fleet will take part again. Remove it if it has left.'
                : 'Enter this owner’s technology and ships. No private player data is imported.'}
            </p>
            <SimulationFields
              allySlot={ally.slot}
              fields={allyFields(fields, ally)}
              edits={edits}
              edit={edit}
            />
            <Button
              type="button"
              variant="secondary"
              onClick={() => removeAlly(ally.id)}
            >
              Remove allied fleet
            </Button>
          </fieldset>
        ))}
        <div className={`${styles.sides} ${styles.alliedActions}`}>
          <Button
            type="button"
            variant="secondary"
            disabled={
              running ||
              allies.filter((a) => a.side === 'attacker').length >= 15
            }
            onClick={() => addAlly('attacker')}
          >
            Add attacking fleet
          </Button>
          <Button
            type="button"
            variant="secondary"
            disabled={
              running ||
              allies.filter((a) => a.side === 'defender').length >= 16
            }
            onClick={() => addAlly('defender')}
          >
            Add defending fleet
          </Button>
        </div>
        {unsupported.length > 0 && (
          <p role="alert">
            This report contains units unsupported by the current combat rules.
            It cannot be simulated without dropping observed forces.
          </p>
        )}
        <div className={styles.runControls}>
          <Button
            type="submit"
            disabled={!prepared.inputs || running || !!unsupported.length}
          >
            {running ? 'Simulating…' : 'Simulate'}
          </Button>
          {prepared.error && <p role="status">{prepared.error}</p>}
          {error && (
            <div>
              <p role="alert">
                Simulation failed. Check your connection and try again.
              </p>
              <ErrorDetails report={error} />
            </div>
          )}
        </div>
      </form>
      {result && (
        <section
          ref={results}
          aria-label="Simulation results"
          aria-live="polite"
        >
          <SimulationOutcomes result={result} />
          <SimulationPlanning result={result} moonTarget={moonTarget} />
        </section>
      )}
      {activeReport && (
        <SimulationFlight
          model={model}
          report={activeReport}
          fields={fields}
          edits={edits}
          onClose={onClose}
        />
      )}
    </div>
  )
}
