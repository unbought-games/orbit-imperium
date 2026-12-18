import { KeelDispatch, KeelReview } from './keel/dispatch'
import { DispatchLoot } from './dispatch-loot'
import { quotedCargoSpace } from '../client-model/dispatch-cargo'
import {
  DispatchCargoControls,
  DispatchFlightControls,
} from './dispatch-controls'
import { RichSelect } from '../ui/rich-select'
import { BodyIllustration } from './body-illustration'
import { PlayerName } from './player-name'
import {
  LocationSummary,
  LocationSummaryMedia,
  LocationSummaryContent,
  LocationSummaryLabel,
  LocationSummaryTitle,
  LocationSummaryDescription,
  LocationSummaryCoordinates,
} from '../ui/location-summary'
import { DispatchShips } from './dispatch-ships'
import { DispatchDestinationPreview } from './dispatch-destination-preview'
import { CoordinateLink } from './coordinate-link'
import { coordinateText, type LocationKind } from '../shell/location-address'
import { DispatchReview } from './dispatch-review'
import type { useDispatch } from './use-dispatch'
import type { DispatchDraft } from './missions'
import { Button, ButtonLink } from '../ui/button'
import { ArrowLeft } from 'lucide-react'
import { FleetSlots } from './fleet-slots'
import { routeTarget } from '../shell/route-target'
import { MissionSelector } from './mission-selector'
import { Field } from '../ui/form'
import { Form } from '../ui/form'
import { Section } from '../ui/section'
import { Heading, Text } from '../ui/typography'
import styles from './missions.module.css'
import { TaskHeader } from '../ui/task-header'
import { DispatchFeedback } from './dispatch-feedback'
import type { components } from '../contracts'
import type { Coordinator } from '../client-model/coordinator'
import { bodyName } from '../ui/format'
import { formatWholeNumber } from '../ui/whole-number'
type S = components['schemas']
export type DispatchViewProps = {
  embedded?: boolean
  model: Coordinator
  view: S['BoundView4']
  body: S['BodyV3']
  draft: DispatchDraft | null
  universeName: string
  occupiedSlots: number
  recentlyCopied: { coordinates: S['Coordinates']; target: LocationKind } | null
  dispatch: ReturnType<typeof useDispatch>
}

/** Feature presentation: session acquisition belongs to the route adapter. */
export function DispatchView({
  model,
  view,
  body,
  draft,
  universeName,
  occupiedSlots,
  recentlyCopied,
  embedded,
  dispatch,
}: DispatchViewProps) {
  const {
    site,
    siteId,
    coordinateProblems,
    coordinatesValid,
    galaxy,
    system,
    position,
    targetProblem,
    attackWarning,
    mission,
    colony,
    setMission,
    holdHours,
    setHoldHours,
    destinationText,
    setDestinationText,
    targetKind,
    setTargetKind,
    destination,
    reportSalvage,
    destinationCoordinates,
    speed,
    setSpeed,
    ships,
    setShips,
    cargo,
    cargoCapacity,
    totalCapacity,
    cargoCapacityMessage,
    editCargo,
    addAllCargo,
    maxCargo,
    quote,
    checkingReview,
    entryNotice,
    error,
    busy,
    now,
    types,
    hasShips,
    quoteRef,
    reviewButtonRef,
    send,
    clear,
    review,
    target,
    playerNames,
    timing,
    timingMessage,
    submittedAttempt,
    submittedCoordinates,
  } = dispatch
  const salvageProblem =
    mission === 'Harvest' && targetKind === 'debris' ? destination.problem : ''
  const salvageDetail = !reportSalvage
    ? undefined
    : reportSalvage.available === '0'
      ? 'No recyclers available at this origin.'
      : reportSalvage.needed === '0'
        ? 'Recycler capacity unavailable. Enter a count to continue.'
        : reportSalvage.suggested !== reportSalvage.needed
          ? `${formatWholeNumber(reportSalvage.available)} of ${formatWholeNumber(reportSalvage.needed)} recyclers available here.`
          : `${formatWholeNumber(reportSalvage.needed)} ${reportSalvage.needed === '1' ? 'recycler' : 'recyclers'} needed to clear this field.`
  const destinationNotice =
    (targetProblem !== salvageProblem ? targetProblem : '') || attackWarning
  const feedback = (
    <DispatchFeedback
      model={model}
      attempt={submittedAttempt}
      destination={submittedCoordinates}
      origin={body.id}
    />
  )
  return (
    <Section className={styles.screen}>
      {(!embedded || quote) && (
        <header className={styles.dispatchHeader} aria-label="Dispatch header">
          <div className={styles.dispatchTitle}>
            {quote ? (
              <Button
                type="button"
                variant="secondary"
                size="icon-small"
                aria-label="Back to edit mission"
                title="Back to edit mission"
                disabled={dispatch.sending}
                onClick={dispatch.editReview}
              >
                <ArrowLeft size={18} aria-hidden="true" />
              </Button>
            ) : (
              <ButtonLink
                variant="secondary"
                size="icon-small"
                aria-label="Back to fleets"
                title="Back to fleets"
                {...routeTarget(universeName, 'fleets', body.id)}
              >
                <ArrowLeft size={18} aria-hidden="true" />
              </ButtonLink>
            )}
            <Heading level={2} className={styles.dispatchHeading}>
              {embedded ? 'Fleet review' : 'Dispatch'}
            </Heading>
          </div>
          <div className={styles.dispatchHeaderActions}>
            <FleetSlots
              used={occupiedSlots}
              total={view.missions.fleet_slots}
            />
          </div>
        </header>
      )}
      {entryNotice && error && (
        <Text tone="danger" role="alert">
          {error}
        </Text>
      )}
      {checkingReview && (
        <Text role="status">Checking fleet availability…</Text>
      )}
      {!quote && (
        <>
          {draft?.attackGroup && (
            <Text role="status">
              Joining an alliance attack. Your fleet must arrive within 130% of
              the group’s remaining flight time. Review the shared arrival
              before launching.
            </Text>
          )}
          <TaskHeader>
            <div className={styles.origin}>
              <LocationSummaryLabel>Origin</LocationSummaryLabel>
              <LocationSummary role="group" aria-label="Origin">
                <LocationSummaryMedia>
                  <BodyIllustration
                    body={body}
                    className={styles.originArt}
                    sizes="(max-width: 479px) 56px, 80px"
                  />
                </LocationSummaryMedia>
                <LocationSummaryContent>
                  <LocationSummaryTitle title={bodyName(body)}>
                    {bodyName(body)}
                  </LocationSummaryTitle>
                  <LocationSummaryDescription>
                    {body.kind} ·{' '}
                    <PlayerName player={view.binding.player} fallback="You" />
                  </LocationSummaryDescription>
                  <LocationSummaryCoordinates>
                    <CoordinateLink
                      at={body.coordinates}
                      target={body.kind === 'Moon' ? 'moon' : 'planet'}
                      label="origin"
                    />
                  </LocationSummaryCoordinates>
                </LocationSummaryContent>
              </LocationSummary>
            </div>
          </TaskHeader>
        </>
      )}
      <div className={styles.dispatchLayout} hidden={!!quote}>
        <Form
          onSubmit={(e) => {
            e.preventDefault()
            if (hasShips && !dispatch.yardBlocked) void review()
          }}
        >
          <fieldset
            className={styles.destinationFields}
            aria-label="Mission and destination"
          >
            <MissionSelector
              value={mission}
              available={
                draft?.attackGroup || siteId
                  ? ['Attack']
                  : view.capabilities
                      .filter((c) => c.enabled)
                      .map((c) => c.capability)
              }
              onChange={(nextMission) => {
                setMission(nextMission)
                if (nextMission === 'DestroyMoon') setTargetKind('moon')
                else if (nextMission === 'Harvest') setTargetKind('debris')
                else if (targetKind === 'debris' || nextMission === 'Colonize')
                  setTargetKind('planet')
                clear()
              }}
            />
            {mission === 'Hold' && (
              <Field>
                Holding duration
                <RichSelect
                  label="Holding duration"
                  appearance="field"
                  value={String(holdHours)}
                  onValueChange={(value) => {
                    setHoldHours(
                      Number(value) as NonNullable<
                        S['FleetIntent4']['hold_hours']
                      >,
                    )
                    clear()
                  }}
                  options={[0, 1, 2, 4, 8, 16, 32].map((h) => ({
                    value: String(h),
                    label:
                      h === 0
                        ? 'Round trip · no defense'
                        : `${h} ${h === 1 ? 'hour' : 'hours'}`,
                    content:
                      h === 0
                        ? 'Round trip · no defense'
                        : `${h} ${h === 1 ? 'hour' : 'hours'}`,
                  }))}
                >
                  {holdHours === 0
                    ? 'Round trip · no defense'
                    : `${holdHours} ${holdHours === 1 ? 'hour' : 'hours'}`}
                </RichSelect>
                <Text>
                  Real hours. Fuel is prepaid and not refunded. Your ships and
                  cargo remain yours.
                </Text>
              </Field>
            )}
            {siteId ? (
              <section aria-label="Personal site destination">
                <Heading level={3}>
                  {site?.title ?? 'Personal introductory site'}
                </Heading>
                <Text>
                  Personal site · [
                  {coordinateText(
                    site?.site.destination.coordinates ?? draft!.coordinates,
                  )}
                  ]
                </Text>
                <Text>
                  Stockpile loot travels aboard surviving ships. Site-local
                  debris cannot be collected.
                </Text>
                <ButtonLink
                  variant="secondary"
                  {...routeTarget(
                    universeName,
                    'overview',
                    view.homeworld_id ?? body.id,
                  )}
                >
                  Return to guidance
                </ButtonLink>
              </section>
            ) : (
              <DispatchDestinationPreview
                readOnly={!!draft?.attackGroup}
                coordinates={destinationCoordinates}
                kind={targetKind}
                target={target}
                lookup={destination.lookup}
                salvageDetail={salvageDetail}
                salvageProblem={salvageProblem || undefined}
                player={view.binding.player}
                playerNames={playerNames}
                value={destinationText}
                universe={universeName}
                error={Object.values(coordinateProblems).find(Boolean)}
                bodies={
                  mission === 'Transport' || mission === 'Deploy'
                    ? destination.bodies
                    : undefined
                }
                selectedBody={destination.selectedBody?.id}
                onSelectBody={(id) => {
                  const planet = destination.bodies.find(
                    (candidate) => candidate.id === id,
                  )
                  if (!planet) return
                  setDestinationText(coordinateText(planet.coordinates))
                  setTargetKind(planet.kind === 'Moon' ? 'moon' : 'planet')
                  clear()
                }}
                onChange={(text, kind) => {
                  setDestinationText(text)
                  if (kind) {
                    setTargetKind(kind)
                    if (kind === 'debris') setMission('Harvest')
                    else if (mission === 'Harvest') setMission('Transport')
                  }
                  clear()
                }}
              />
            )}
            {recentlyCopied && !draft?.attackGroup && !siteId && (
              <Text>
                Recently copied in game: [
                {coordinateText(recentlyCopied.coordinates)}]{' '}
                <Button
                  type="button"
                  onClick={() => {
                    setDestinationText(
                      coordinateText(recentlyCopied.coordinates),
                    )
                    setTargetKind(recentlyCopied.target)
                    if (recentlyCopied.target === 'debris')
                      setMission('Harvest')
                    else if (mission === 'Harvest') setMission('Transport')
                    clear()
                  }}
                >
                  Use destination
                </Button>
              </Text>
            )}
            {destinationNotice && (
              <Text
                className={styles.destinationNotice}
                tone="danger"
                role="status"
              >
                {destinationNotice}
              </Text>
            )}
          </fieldset>
          {!quote && (
            <KeelDispatch
              read={dispatch.yardRead}
              defenses={dispatch.keelDefenses}
              change={(v) => {
                dispatch.setDefenses(v)
                clear()
              }}
              at={timing ? now + timing.duration_ms : undefined}
              hold={mission === 'Hold' ? holdHours : undefined}
            />
          )}
          <DispatchShips
            key={body.id}
            view={view}
            body={body}
            types={types}
            ships={ships}
            onNormalize={(id) => setShips({ ...ships, [id]: '0' })}
            onAddAll={(allShips) => {
              setShips(allShips)
              clear()
            }}
            onChange={(id, value) => {
              setShips({ ...ships, [id]: value })
              clear()
            }}
          />
          <DispatchCargoControls
            cargo={cargo}
            space={cargoCapacity}
            total={totalCapacity}
            message={cargoCapacityMessage}
            disabled={busy || !coordinatesValid || !!targetProblem || !hasShips}
            onNormalize={editCargo}
            onChange={(index, value) => {
              editCargo(index, value)
              clear()
            }}
            onFill={(resource) => {
              if (resource === 'all') void addAllCargo()
              else void maxCargo(resource)
            }}
          />
          {!quote && mission === 'Attack' && !siteId && (
            <DispatchLoot
              model={model}
              target={target}
              revision={view.viewer_revision}
              space={cargoCapacity}
              hasShips={hasShips}
              universeName={universeName}
              origin={body.id}
            />
          )}
          <DispatchFlightControls
            speed={speed}
            onChange={(speed) => {
              setSpeed(speed)
              clear()
            }}
            timing={{
              holdingMs: mission === 'Hold' ? holdHours * 3600000 : 0,
              terms: timing,
              availableFuel: body.amounts.deuterium,
              mission,
              now,
              message: timingMessage,
            }}
          />
          {!entryNotice && error && (
            <Text tone="danger" role="alert">
              {error}
            </Text>
          )}
          {siteId && (targetProblem || error) && (
            <div className={styles.actions}>
              <ButtonLink
                variant="secondary"
                {...routeTarget(universeName, 'fleets', body.id)}
              >
                View fleets
              </ButtonLink>
              <ButtonLink
                variant="secondary"
                {...routeTarget(universeName, 'shipyard', body.id)}
              >
                Open Shipyard
              </ButtonLink>
              <ButtonLink
                variant="secondary"
                {...routeTarget(
                  universeName,
                  'resources',
                  body.id,
                  'DeuteriumSynthesizer',
                )}
              >
                Develop fuel production
              </ButtonLink>
            </div>
          )}
          {feedback}
          <Button
            ref={reviewButtonRef}
            disabled={
              dispatch.yardBlocked ||
              busy ||
              !coordinatesValid ||
              !!targetProblem ||
              !hasShips
            }
          >
            {busy ? 'Reviewing…' : 'Review fleet'}
          </Button>
        </Form>
      </div>
      {quote && (
        <DispatchReview
          site={site}
          quote={quote}
          body={body}
          view={view}
          target={target}
          playerNames={playerNames}
          coordinates={{
            galaxy: Number(galaxy),
            system: Number(system),
            position: Number(position),
          }}
          now={now}
          donation={
            dispatch.yardBlocked ? (
              <KeelDispatch
                read={dispatch.yardRead}
                defenses={!!quote.intent.keel_defenses}
              />
            ) : dispatch.donation ? (
              <KeelReview
                yard={dispatch.donation}
                intent={quote.intent}
                at={now + quote.duration_ms}
              />
            ) : undefined
          }
          raidPlanning={
            mission === 'Attack' && !siteId ? (
              <DispatchLoot
                model={model}
                target={
                  quote.intent.destination.type === 'Body'
                    ? {
                        id: quote.intent.destination.id,
                        owner: quote.intent.destination.expected_owner,
                        kind: quote.intent.destination.expected_kind,
                      }
                    : target
                }
                revision={view.viewer_revision}
                space={quotedCargoSpace(quote)}
                hasShips={quote.intent.ships.length > 0}
                universeName={universeName}
                origin={body.id}
              />
            ) : undefined
          }
          colonyWarning={
            colony.reason ??
            (colony.count >= colony.capacity ? colony.warning : undefined)
          }
          panelRef={quoteRef}
          onSend={() => void send()}
          reviewState={dispatch.reviewPanel}
          onEdit={dispatch.editReview}
          sending={dispatch.sending}
          disabled={!dispatch.canSend}
        />
      )}
    </Section>
  )
}
