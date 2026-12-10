import { QueueTerms } from './development-queue'
import { JumpGate } from '../jump-gate'
import { PhalanxFacility } from '../phalanx-facility'
import { AllianceDepot } from '../alliance-depot'
import { SiloSummary } from '../missile-inventory'
import {
  DurationValue,
  ResourceQuantity,
  ResourceSummary,
} from '../../ui/number-value'
import { progressionCommand } from './options'
import { ArrowDown, ArrowUp, TriangleAlert } from 'lucide-react'
import { Button } from '../../ui/button'
import { InfoTooltip } from '../../ui/info-tooltip'
import { ConfirmationButton } from '../../ui/confirmation-button'
import { label } from '../../ui/format'
import { ProgressionBlockers } from './quote-review'
import { pending, type ProgressionProps } from './shared'
import type { BoundProgressionOptions } from '../../client-model/commands'
import type { CatalogContent } from './catalog-content'
import { buildingProgress } from '../../client-model/building-progress'
import { currentServerTime } from '../../client-model/game-projection'
import { buildingUnavailableReason } from './building-availability'
import { ConstructionDetails } from './construction-details'
import {
  buildingInsights,
  affordabilityForecast,
  constructionProjection,
} from './detail-insights'
import {
  DetailLayout,
  DetailSection,
  DetailStat,
  DetailRow,
} from './detail-layout'
import {
  BenefitValue,
  benefitLabel,
  StorageInsight,
  DecisionCosts,
} from './detail-metrics'
import styles from './detail-layout.module.css'
import { ProgressionActionFeedback } from './action-feedback'
import { TechnicalData } from './technical-data'
import { BuildingBenefits } from './building-benefits'

export function BuildingDetails({
  building,
  level,
  proposal,
  loading,
  error,
  action,
  onInspect,
  ...props
}: ProgressionProps & {
  building: CatalogContent
  level: number
  proposal: BoundProgressionOptions | null
  loading: boolean
  error: string
  action: 'Upgrade' | 'Demolition'
  onInspect: (action: 'Upgrade' | 'Demolition') => void
}) {
  const { view, body, coordinator: model } = props
  const state = model.store.getState()
  const progress = buildingProgress(state, body.id)
  const work = progress?.building === building.id ? progress : null
  const title = label(building.id)
  const queued = proposal?.queue_position
  const firstBuild =
    (proposal?.terms?.type === 'Building'
      ? proposal.terms.source_level
      : level) === 0 && action === 'Upgrade'
  const terms = proposal?.terms?.type === 'Building' ? proposal.terms : null
  const freeDemolition =
    action === 'Demolition' &&
    terms &&
    Object.values(terms.paid).every((amount) => amount === '0')
  const entry = view.catalog.find(
    (entry) => entry.key.kind === 'Building' && entry.key.id === building.id,
  )
  const unavailable = buildingUnavailableReason(entry, body, building.id)
  const command = progressionCommand(proposal)
  const runningForecast = proposal?.active_forecast
  const activeProjection = work
    ? runningForecast?.operation === work.operationId
      ? runningForecast
      : queued
        ? null
        : constructionProjection(proposal, body, work)
    : null
  const insight = buildingInsights(view, body, building.id, proposal)
  const currentInsight =
    queued || work
      ? buildingInsights(view, body, building.id, activeProjection)
      : insight
  const isMine = insight.benefit?.kind.endsWith('PerHour') ?? false
  const canBuild =
    !unavailable &&
    !loading &&
    !!command &&
    !proposal?.blockers.length &&
    !pending(model, command)
  const forecast = terms ? affordabilityForecast(view, body, terms.paid) : null
  const now = currentServerTime(state)
  const submit = () => {
    if (canBuild && command) void model.send(command, proposal ?? undefined)
  }
  const actionText = terms
    ? queued
      ? action === 'Demolition'
        ? `Queue demolition to level ${terms.target_level}`
        : `Queue level ${terms.target_level}`
      : action === 'Upgrade'
        ? firstBuild
          ? `Build ${title}`
          : `Build level ${terms.target_level}`
        : `Demolish to level ${terms.target_level}`
    : loading
      ? 'Loading…'
      : 'Unavailable'
  return (
    <DetailLayout
      content={building}
      back={props.selection.back}
      footer={
        (!work || queued) &&
        !unavailable &&
        !['Terraformer', 'LunarBase'].includes(building.id) &&
        (level > 0 || action === 'Demolition') && (
          <Button
            variant={action === 'Upgrade' ? 'destructive' : 'secondary'}
            aria-label={
              action === 'Upgrade'
                ? `Demolish ${title}`
                : `Review upgrade ${title}`
            }
            disabled={loading}
            onClick={() =>
              onInspect(action === 'Upgrade' ? 'Demolition' : 'Upgrade')
            }
          >
            {action === 'Upgrade' ? (
              <ArrowDown size={16} />
            ) : (
              <ArrowUp size={16} />
            )}
            {action === 'Upgrade' ? 'Tear down' : 'Review upgrade'}
          </Button>
        )
      }
    >
      {level > 0 && (
        <DetailSection label="Current level and benefit">
          <div className={styles.stats}>
            <DetailStat label="Current level">Level {level}</DetailStat>
            {currentInsight.benefit && (
              <DetailStat
                label={benefitLabel(currentInsight.benefit, body.kind)}
              >
                <span className={styles.productionValue}>
                  <BenefitValue insight={currentInsight.benefit} />
                  {currentInsight.productionPaused && (
                    <InfoTooltip
                      label="Storage capacity reached"
                      description="Production is paused because storage is full. It resumes when storage has room. The values shown are production before storage limits."
                      className={styles.capacityWarning}
                    >
                      <TriangleAlert size={18} aria-hidden="true" />
                    </InfoTooltip>
                  )}
                </span>
              </DetailStat>
            )}
          </div>
          {currentInsight.storage && !isMine && (
            <StorageInsight
              storage={currentInsight.storage}
              showRate={!currentInsight.benefit?.planetTotal}
            />
          )}
        </DetailSection>
      )}
      {currentInsight.productionPaused && level === 0 && (
        <p className={styles.note}>
          Production is paused because storage is full. It resumes when storage
          has room.
        </p>
      )}
      {work && (
        <ConstructionDetails
          work={work}
          model={model}
          summary={
            <>
              {loading && <p role="status">Loading completion forecast…</p>}
              {error && (
                <p role="alert">
                  {error}{' '}
                  <Button variant="secondary" onClick={() => onInspect(action)}>
                    Retry
                  </Button>
                </p>
              )}
              {activeProjection &&
              (currentInsight.benefit || currentInsight.energy.show) ? (
                <>
                  <dl className={styles.compare}>
                    <BuildingBenefits
                      insight={currentInsight}
                      action={
                        work.direction === 'down' ? 'Demolition' : 'Upgrade'
                      }
                      firstBuild={level === 0 && work.direction === 'up'}
                      building={building}
                      view={view}
                      body={body}
                    />
                  </dl>
                  <p className={styles.note}>
                    {currentInsight.benefit?.qualifier
                      ? `On completion: ${currentInsight.benefit.qualifier.toLowerCase()}.`
                      : 'On completion.'}
                  </p>
                </>
              ) : (
                !activeProjection &&
                !loading &&
                !error && <p role="status">Completion forecast unavailable.</p>
              )}
            </>
          }
        />
      )}
      {(!work ||
        queued ||
        proposal?.blockers.some((b) => b.code === 'QueueCapacity')) && (
        <DetailSection
          title={
            firstBuild
              ? unavailable
                ? undefined
                : 'First Build'
              : action === 'Demolition'
                ? `Tear down to level ${terms?.target_level ?? Math.max(0, level - 1)}`
                : `Next · level ${terms?.target_level ?? level + 1}`
          }
          label="Target level and benefit"
        >
          {unavailable && <p role="status">{unavailable}</p>}
          {loading && <p role="status">Loading building details…</p>}
          {error && (
            <p role="alert">
              {error}{' '}
              <Button variant="secondary" onClick={() => onInspect(action)}>
                Retry
              </Button>
            </p>
          )}
          {terms && !unavailable && (
            <>
              <dl className={styles.compare}>
                {freeDemolition ? (
                  <DetailRow label="Demolition cost">Free</DetailRow>
                ) : (
                  <DecisionCosts
                    title={
                      action === 'Upgrade'
                        ? firstBuild
                          ? 'Build cost'
                          : 'Upgrade cost'
                        : 'Demolition cost'
                    }
                    cost={terms.paid}
                    available={body.amounts}
                    forecast={forecast!}
                  />
                )}
                <BuildingBenefits
                  insight={insight}
                  action={action}
                  firstBuild={firstBuild}
                  building={building}
                  view={view}
                  body={body}
                />
                <DetailRow
                  label={
                    action === 'Demolition' ? 'Demolition time' : 'Build time'
                  }
                >
                  <DurationValue milliseconds={terms.duration_ms} />
                </DetailRow>
                {BigInt(terms.required_energy) > 0n && (
                  <DetailRow label="Gross energy required">
                    <ResourceQuantity
                      resource="energy"
                      value={terms.required_energy}
                    />
                    {' · '}
                    <ResourceQuantity
                      resource="energy"
                      value={insight.energy.grossSupply}
                    />
                    {' available'}
                  </DetailRow>
                )}
              </dl>
              {body.kind === 'Moon' &&
                action === 'Upgrade' &&
                building.id !== 'LunarBase' &&
                body.fields - body.fields_used - body.fields_reserved === 1 && (
                  <p className={styles.note}>
                    This upgrade uses the last free field. Expand Lunar Base
                    first to leave room for more construction, or demolish a
                    facility before expanding later.
                  </p>
                )}
              {BigInt(terms.required_energy) > 0n && (
                <p className={styles.note}>
                  Required at the start only; energy is not consumed or
                  reserved.
                </p>
              )}
              {insight.benefit?.qualifier &&
                (!firstBuild || !insight.benefit.planetTotal) && (
                  <p className={styles.note}>{insight.benefit.qualifier}.</p>
                )}
            </>
          )}
          {queued && !proposal?.blockers.length && (
            <QueueTerms position={queued} />
          )}
          {proposal && (
            <ProgressionBlockers
              proposal={proposal}
              view={view}
              body={body}
              now={now}
              resourceWait={forecast?.wait ?? null}
              resourcesInCosts={!!terms && !unavailable}
            />
          )}
          {!unavailable && (
            <>
              {action === 'Demolition' ? (
                <ConfirmationButton
                  key={`${building.id}:${terms?.target_level}:${proposal?.terms_hash}`}
                  className={styles.action}
                  variant="destructive"
                  aria-label={queued ? actionText : 'Confirm demolition'}
                  disabled={!canBuild}
                  dialogTitle={`Tear down ${title}?`}
                  confirmLabel="Confirm demolition"
                  cancelLabel="Keep this level"
                  review={
                    <>
                      <p>
                        Reduce {title} from level {terms?.source_level ?? level}{' '}
                        to {terms?.target_level}. Its benefits will decrease.
                      </p>
                      {terms && (
                        <>
                          <p>
                            Cost:{' '}
                            {freeDemolition ? (
                              'Free'
                            ) : (
                              <ResourceSummary value={terms.paid} />
                            )}
                          </p>
                          <p>
                            Time:{' '}
                            <DurationValue milliseconds={terms.duration_ms} />
                          </p>
                        </>
                      )}
                    </>
                  }
                  onConfirm={submit}
                >
                  {actionText}
                </ConfirmationButton>
              ) : (
                <Button
                  className={styles.action}
                  aria-label={queued ? actionText : 'Confirm upgrade'}
                  data-analytics="confirm_upgrade"
                  disabled={!canBuild}
                  onClick={submit}
                >
                  {actionText}
                </Button>
              )}
            </>
          )}
          {!loading && !terms && !error && !unavailable && (
            <p>Construction is unavailable.</p>
          )}
        </DetailSection>
      )}
      {building.id === 'AllianceDepot' && view.protocol === 4 && (
        <AllianceDepot model={model} view={view} body={body} showEmpty />
      )}
      {building.id === 'SensorPhalanx' && <PhalanxFacility body={body} />}
      {building.id === 'JumpGate' && view.protocol === 4 && (
        <JumpGate key={body.id} model={model} body={body.id} />
      )}
      {building.id === 'MissileSilo' && <SiloSummary body={body} />}
      {entry && (
        <TechnicalData
          key={entry.key.id}
          entry={entry}
          view={view}
          body={body}
        />
      )}
      <ProgressionActionFeedback
        model={model}
        body={body.id}
        item={{ kind: 'Building', id: building.id }}
      />
    </DetailLayout>
  )
}
