import { QueueTerms } from './development-queue'
import {
  DurationValue,
  ResourceSummary,
  ResourceQuantity,
  NumberValue,
} from '../../ui/number-value'
import { progressionCommand, technologyRequest } from './options'
import { useId, type ReactNode } from 'react'
import { InputWithAction, FillButton } from '../../ui/input-with-action'
import { manufacturingOrderAvailable } from './manufacturing-order'
import { maximumManufacturingQuantity } from './manufacturing-preview'
import { SatelliteOutput } from './satellite-output'
import { ManufacturingOrderSummary } from './manufacturing-order-summary'
import { Network } from 'lucide-react'
import { Button } from '../../ui/button'
import { Field, NumberInput } from '../../ui/form'
import { ResourceCosts } from '../../ui/resource-costs'
import { CatalogItemLink } from '../../ui/catalog-item-link'
import { Requirements } from '../../ui/requirements'
import { label } from '../../ui/format'
import { ProgressionBlockers } from './quote-review'
import { pending, type ProgressionProps } from './shared'
import { TechnicalData } from './technical-data'
import { catalogContent } from './catalog-content'
import type { BoundProgressionOptions } from '../../client-model/commands'
import type { components } from '../../contracts'
import { ScrapMissiles, SiloSummary } from '../missile-inventory'
import { ResearchLabs } from './research-labs'
import { ResearchWorkDetails } from './research-work-details'
import { researchProgress } from '../../client-model/research-progress'
import { currentServerTime } from '../../client-model/game-projection'
import { useManufacturingOrder } from './use-manufacturing-order'
import { unitCounts } from './unit-counts'
import {
  DetailLayout,
  type DetailLayoutProps,
  DetailSection,
  DetailStat,
  DetailRow,
} from './detail-layout'
import {
  DecisionCosts,
  DecisionCostAvailability,
  EnergyAdvice,
} from './detail-metrics'
import { affordabilityForecast, nextLevelDependents } from './detail-insights'
import styles from './detail-layout.module.css'
import { ProgressionActionFeedback } from './action-feedback'

export function TechnologyDetails({
  entry,
  count,
  proposal,
  loading,
  error,
  quantity,
  onQuantity,
  onInspect,
  onTechnology,
  renderLayout = (layout) => <DetailLayout {...layout} />,
  orderLayout = 'inline',
  ...props
}: ProgressionProps & {
  entry: components['schemas']['CatalogEntry3']
  count: number | string
  proposal: BoundProgressionOptions | null
  loading: boolean
  error: string
  quantity: string
  onQuantity: (value: string) => void
  onInspect: () => void
  onTechnology: () => void
  renderLayout?: (layout: DetailLayoutProps) => ReactNode
  orderLayout?: 'inline' | 'stacked'
}) {
  const { coordinator: model, body, page, view } = props
  const unavailable = !entry.enabled || !entry.body_kinds.includes(body.kind)
  const state = model.store.getState()
  const research = researchProgress(state)
  const activeResearch =
    entry.key.kind === 'Research' && research?.research === entry.key.id
      ? research
      : null
  const quantityErrorId = useId()
  const manufacture =
    entry.key.kind === 'Ship' ||
    entry.key.kind === 'Defense' ||
    entry.key.kind === 'Missile'
  const quantityError =
    manufacture &&
    quantity !== '' &&
    quantity !== '0' &&
    !technologyRequest(entry.key, body.id, 'Upgrade', quantity)
      ? 'Enter a positive whole quantity within the supported range.'
      : ''
  const order = useManufacturingOrder(
    model,
    view,
    manufacture ? proposal : null,
    quantity,
    onInspect,
    () => onQuantity('0'),
  )
  const display = manufacture ? order.preview : proposal
  const terms = display?.terms
  const material =
    terms?.type === 'Research' || terms?.type === 'Manufacture' ? terms : null
  const command = progressionCommand(proposal)
  const title = label(entry.key.id)
  const inventoryView =
    state.view && state.view.protocol !== 2 ? state.view : view
  const inventory = unitCounts(
    inventoryView,
    inventoryView.bodies.find((x) => x.id === body.id) ?? body,
    entry,
  )
  const orderTitle = page === 'shipyard' ? 'Shipyard' : 'Defenses'
  const now = currentServerTime(state)
  const canBuild =
    !unavailable &&
    (manufacture
      ? order.canBuild
      : !loading &&
        !!command &&
        !proposal?.blockers.length &&
        !pending(model, command))
  const forecast = material
    ? affordabilityForecast(view, body, material.paid)
    : null
  const dependents =
    material?.type === 'Research'
      ? nextLevelDependents(
          view,
          entry.key,
          Number(count),
          material.target_level,
        )
      : []
  const supportsMax = entry.key.kind === 'Ship' || entry.key.kind === 'Defense'
  const maximum =
    supportsMax &&
    !unavailable &&
    manufacturingOrderAvailable(model, body.id, order.busy)
      ? maximumManufacturingQuantity(proposal, body, view)
      : 0n
  const quantityField = (
    <Field className={styles.quantity}>
      <span className={styles.quantityLabel}>Qty</span>
      <NumberInput
        aria-label={`${orderTitle} quantity`}
        aria-invalid={!!quantityError}
        aria-describedby={quantityError ? quantityErrorId : undefined}
        value={quantity}
        onChange={(e) => onQuantity(e.target.value)}
        required
      />
    </Field>
  )
  return renderLayout({
    content: catalogContent(entry.key),
    back: props.selection.back,
    footer: (
      <>
        <Button variant="secondary" onClick={onTechnology}>
          <Network size={16} />
          Technology tree
        </Button>
        <details>
          <summary>Requirements & order terms</summary>
          <Requirements
            requirements={entry.requirements}
            view={view}
            body={body}
          />
          <p>
            {manufacture
              ? 'Prepaid · shared ship/defense queue. No cancellation, pause, or reordering.'
              : 'One research project at a time. Full refund if cancelled before completion.'}
          </p>
          {material?.type === 'Manufacture' && material.quantity !== '1' && (
            <p>
              Cost per unit: <ResourceSummary value={material.unit_cost} />
            </p>
          )}
          {material && (
            <ResourceCosts cost={material.paid} available={body.amounts} />
          )}
        </details>
      </>
    ),
    children: (
      <>
        <DetailSection
          label={manufacture ? 'Unit inventory' : 'Current research level'}
        >
          <div className={styles.stats}>
            {manufacture ? (
              <>
                <DetailStat label="Stationed">
                  <NumberValue value={inventory.stationed} />
                </DetailStat>
                {inventory.flying !== null && (
                  <DetailStat label="In flight from here">
                    <NumberValue value={inventory.flying} />
                  </DetailStat>
                )}
                <DetailStat label="On order">
                  <NumberValue value={inventory.ordered} />
                </DetailStat>
              </>
            ) : (
              <>
                <DetailStat label="Current level">Level {count}</DetailStat>
                {entry.key.id === 'IntergalacticResearchNetwork' && (
                  <DetailStat
                    label="Remote lab capacity"
                    hint="Eligible labs only; the origin is always included."
                  >
                    {count} → {Number(count) + 1}
                  </DetailStat>
                )}
              </>
            )}
          </div>
        </DetailSection>
        {activeResearch && (
          <ResearchWorkDetails
            research={activeResearch}
            model={model}
            bodies={view.bodies}
          />
        )}
        {(!activeResearch ||
          proposal?.queue_position ||
          proposal?.blockers.some((b) => b.code === 'QueueCapacity')) && (
          <DetailSection
            title={
              manufacture
                ? 'New order'
                : `Next · level ${material?.type === 'Research' ? material.target_level : Number(count) + 1}`
            }
          >
            {unavailable && (
              <p>
                {!entry.enabled
                  ? 'Unavailable in this universe.'
                  : `Unavailable on this ${body.kind.toLowerCase()}.`}
              </p>
            )}
            {!manufacture && loading && (
              <p role="status">Loading technology details…</p>
            )}
            {!manufacture && error && (
              <div role="alert">
                {error}{' '}
                <Button variant="secondary" onClick={onInspect}>
                  Retry
                </Button>
              </div>
            )}
            {entry.key.kind === 'Ship' && entry.key.id === 'SolarSatellite' && (
              <SatelliteOutput
                view={view}
                body={body}
                inventory={inventory}
                quantity={order.preview?.terms.quantity}
              />
            )}
            {manufacture && (
              <ManufacturingOrderSummary
                source={proposal}
                preview={order.preview}
                view={view}
                body={body}
                title={title}
                now={now}
              />
            )}
            {!manufacture &&
              !loading &&
              !error &&
              material?.type === 'Research' && (
                <>
                  <dl className={styles.compare}>
                    <DetailRow label="Research time">
                      <DurationValue milliseconds={material.duration_ms} />
                    </DetailRow>
                    {material.type === 'Research' && (
                      <DetailRow label="Effective laboratory level">
                        {material.effective_lab}
                      </DetailRow>
                    )}
                    {material.type === 'Research' &&
                      BigInt(material.required_energy) > 0n && (
                        <>
                          <DetailRow label="Gross energy required to start">
                            <ResourceQuantity
                              resource="energy"
                              value={material.required_energy}
                            />
                          </DetailRow>
                          <DetailRow label="This planet’s gross production">
                            <ResourceQuantity
                              resource="energy"
                              value={body.energy.supply}
                            />
                          </DetailRow>
                        </>
                      )}

                    {dependents.length > 0 && (
                      <DetailRow label="Required for">
                        {dependents.map((item, index) => (
                          <span key={`${item.kind}:${item.id}`}>
                            {index > 0 && ', '}
                            <CatalogItemLink
                              item={item}
                              body={body.id}
                              className={styles.inlineLink}
                            />
                          </span>
                        ))}
                      </DetailRow>
                    )}
                    {material.paid.metal === '0' &&
                    material.paid.crystal === '0' &&
                    material.paid.deuterium === '0' ? (
                      <DetailRow label="Research cost">No materials</DetailRow>
                    ) : (
                      <DecisionCosts
                        title="Research cost"
                        cost={material.paid}
                        available={body.amounts}
                        forecast={forecast!}
                      />
                    )}
                  </dl>
                  <ResearchLabs
                    labs={material.labs}
                    host={material.host}
                    bodies={view.bodies}
                  />
                  {display?.blockers.some(
                    (blocker) => blocker.code === 'EnergyRequired',
                  ) && (
                    <p className={styles.note}>
                      <EnergyAdvice view={view} body={body} construction />
                    </p>
                  )}
                </>
              )}
            {proposal?.queue_position && !proposal.blockers.length && (
              <QueueTerms position={proposal.queue_position} />
            )}
            <div
              className={manufacture ? styles.orderAction : undefined}
              data-order-layout={manufacture ? orderLayout : undefined}
            >
              {manufacture &&
                (supportsMax ? (
                  <InputWithAction>
                    {quantityField}
                    <FillButton
                      aria-label={`Max ${title} quantity`}
                      disabled={maximum === 0n}
                      onClick={() => onQuantity(maximum.toString())}
                    />
                  </InputWithAction>
                ) : (
                  quantityField
                ))}
              <Button
                data-analytics="confirm_technology_action"
                className={styles.action}
                aria-label={
                  manufacture
                    ? 'Build'
                    : proposal?.queue_position
                      ? 'Queue research'
                      : 'Confirm research'
                }
                disabled={!canBuild}
                onClick={() => {
                  if (!canBuild) return
                  if (manufacture) void order.build()
                  else if (command)
                    void model.send(command, proposal ?? undefined)
                }}
              >
                {manufacture ? (
                  order.busy ? (
                    'Confirming'
                  ) : (
                    <span className={styles.orderLabel}>
                      Order {quantity}
                      <span className={styles.orderItem}> {title}</span>
                    </span>
                  )
                ) : proposal?.queue_position ? (
                  'Queue research'
                ) : (
                  'Research'
                )}
              </Button>
            </div>
            {manufacture && loading && (
              <p role="status">Loading technology details…</p>
            )}
            {manufacture && error && (
              <div role="alert">
                {error}{' '}
                <Button variant="secondary" onClick={onInspect}>
                  Retry
                </Button>
              </div>
            )}
            {quantityError && (
              <p id={quantityErrorId} role="alert">
                {quantityError}
              </p>
            )}
            {manufacture && order.preview && forecast && (
              <DecisionCostAvailability
                cost={order.preview.terms.paid}
                available={body.amounts}
                forecast={forecast}
              />
            )}
            {display && (
              <ProgressionBlockers
                proposal={display}
                view={view}
                body={body}
                now={now}
                resourceWait={forecast?.wait ?? null}
                resourcesInCosts={!loading && !error && !!material}
              />
            )}
            {!manufacture && !loading && !error && !material && (
              <p>Research is unavailable.</p>
            )}
            {order.error && <p role="alert">{order.error}</p>}
            {manufacture && (
              <ProgressionActionFeedback
                model={model}
                body={body.id}
                item={entry.key}
              />
            )}
          </DetailSection>
        )}
        {entry.key.kind === 'Missile' && (
          <>
            <SiloSummary body={body} />
            <ScrapMissiles
              coordinator={model}
              body={body}
              item={entry.key.id}
            />
          </>
        )}
        <TechnicalData
          key={`${entry.key.kind}:${entry.key.id}`}
          entry={entry}
          view={view}
          body={body}
        />
        {!manufacture && (
          <ProgressionActionFeedback
            model={model}
            body={body.id}
            item={entry.key}
          />
        )}
      </>
    ),
  })
}
