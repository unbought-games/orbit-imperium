import { Button } from '../ui/button'
import {
  FleetPlanningTimestamp,
  fleetTimeLabels,
} from './fleet-planning-timestamp'
import { Link } from '../ui/link'
import { routeTarget } from '../shell/route-target'
import { useProfileSource } from '../shell/player-profiles-context'
import { missionOptions } from './mission-options'
import type { Ref, ReactNode } from 'react'
import type { components } from '../contracts'
import { flightDuration, flightSchedule } from '../client-model/dispatch-timing'
import { bodyName, label } from '../ui/format'
import { Heading, Text } from '../ui/typography'
import {
  NumberValue,
  ResourceNumber,
  ResourceQuantity,
  ResourceSummary,
} from '../ui/number-value'
import { QuoteAction, QuotePanel } from '../ui/quote-panel'
import { CoordinateLink } from './coordinate-link'
import { PlayerName } from './player-name'
import {
  cargoEstimateNote,
  dispatchSendLabel,
  missionReturnNote,
  reviewDestination,
  type DispatchTarget,
} from './dispatch-review-model'
import { FleetRouteTrack } from './fleet-flight-route'
import { destructionChance } from './moon-destruction'
import { fleetShipCount } from './command-hud/fleet-summary'
import { ShipComposition } from './ship-composition'
import styles from './missions.module.css'
type S = components['schemas']

export function DispatchReview({
  universe,
  quote,
  body,
  view,
  target,
  site,
  playerNames,
  coordinates,
  now,
  raidPlanning,
  colonyWarning,
  disabled,
  reviewState,
  sending,
  onEdit,
  panelRef,
  onSend,
}: {
  universe: string
  quote: S['FleetTerms4']
  body: S['BodyV3']
  view: S['BoundView4']
  site?: S['TutorialSite4']
  target?: DispatchTarget
  playerNames?: S['PublicPlayerNames4']
  coordinates: S['Coordinates']
  now: number
  raidPlanning?: ReactNode
  colonyWarning?: string | null
  disabled: boolean
  sending: boolean
  onEdit: () => void
  reviewState: ReturnType<typeof import('./use-fleet-review').useFleetReview>
  panelRef: Ref<HTMLElement>
  onSend: () => void
}) {
  const reviewed = reviewState.state?.reviewed
  const cargoNote = cargoEstimateNote(quote.intent.cargo_fill)
  const mission = quote.intent.mission
  const Icon = missionOptions[mission].icon
  const destination = reviewDestination(
    quote.intent.destination,
    coordinates,
    target,
    site,
  )
  useProfileSource(
    destination.owner
      ? { type: 'Rankings', players: [destination.owner] }
      : null,
  )

  const group = view.attack_groups?.find(
    (g) => g.id === quote.intent.attack_group,
  )
  const schedule = flightSchedule(
    quote.duration_ms,
    now,
    mission,
    quote.holding?.duration_ms,
    group?.arrival_at,
  )
  const shipCount = fleetShipCount(quote.intent.ships)
  return (
    <QuotePanel
      as="section"
      aria-label="Fleet quote"
      tabIndex={-1}
      ref={panelRef}
      className={styles.review}
      onKeyDown={(event) => {
        if (
          event.key !== 'Enter' ||
          event.target !== event.currentTarget ||
          event.repeat ||
          event.nativeEvent.isComposing ||
          event.altKey ||
          event.ctrlKey ||
          event.metaKey ||
          event.shiftKey ||
          disabled
        )
          return
        event.preventDefault()
        onSend()
      }}
    >
      <div className={styles.reviewSummary}>
        <Heading level={2} className={styles.reviewHeading}>
          <strong data-mission={mission}>
            <Icon aria-hidden="true" />
            {label(mission)}
          </strong>
        </Heading>
        <span>
          <NumberValue value={shipCount} />{' '}
          {shipCount === 1n ? 'ship' : 'ships'}
        </span>
      </div>
      <div className={styles.reviewRoute} aria-label="Flight route">
        <FleetRouteTrack
          home={{ kind: body.kind, art: body }}
          target={
            quote.intent.destination.type === 'Body'
              ? {
                  kind: quote.intent.destination.expected_kind,
                  art: {
                    id: quote.intent.destination.id,
                    kind: quote.intent.destination.expected_kind,
                    coordinates: destination.coordinates,
                  },
                }
              : { kind: quote.intent.destination.type }
          }
          label={`Planned flight from ${bodyName(body)} to ${destination.name}`}
        />
        <div className={styles.reviewEndpoints}>
          <div>
            <strong>{bodyName(body)}</strong>
            <CoordinateLink
              at={body.coordinates}
              label="origin"
              target={body.kind === 'Moon' ? 'moon' : 'planet'}
              known={{ owner: view.binding.player }}
            />
            <span>
              <PlayerName player={view.binding.player} fallback="You" />
            </span>
          </div>
          <div className={styles.reviewDuration}>
            <span>One-way flight</span>
            <strong>{flightDuration(quote.duration_ms)}</strong>
            <small>at {quote.intent.speed_percent}% speed</small>
          </div>
          <div>
            <strong>{destination.name}</strong>
            {destination.kind === 'site' ? (
              <span>
                Personal site · [{destination.coordinates.galaxy}:
                {destination.coordinates.system}:
                {destination.coordinates.position}]
              </span>
            ) : (
              <CoordinateLink
                at={destination.coordinates}
                label="destination"
                target={destination.kind}
                known={{
                  owner: destination.owner,
                  empty: quote.intent.destination.type === 'EmptyPosition',
                  debris: destination.kind === 'debris',
                }}
              />
            )}
            <span>
              {destination.owner ? (
                <PlayerName player={destination.owner} names={playerNames} />
              ) : destination.kind === 'site' ? (
                'NPC encounter'
              ) : (
                'Unowned'
              )}
            </span>
          </div>
        </div>
      </div>
      {quote.moon_destruction && (
        <section
          className={styles.reviewRisk}
          aria-label="Moon destruction odds"
        >
          <Heading level={3} className={styles.reviewGroupHeading}>
            Moon destruction odds
          </Heading>
          <dl className={styles.reviewFacts}>
            <div>
              <dt>
                Destroy the{' '}
                {quote.moon_destruction.diameter_km.toLocaleString()} km moon
              </dt>
              <dd>
                {destructionChance(quote.moon_destruction.moon_chance_ppm)}
              </dd>
            </div>
            <div>
              <dt>Lose the entire fleet</dt>
              <dd>
                {destructionChance(quote.moon_destruction.fleet_loss_ppm)}
              </dd>
            </div>
          </dl>
          <Text className={styles.reviewNote}>
            These odds assume victory with every selected Dreadnought surviving
            combat. Fewer survivors reduce the chance to destroy the moon. The
            entire fleet, including escorts and cargo, can be lost whether the
            moon survives or falls.
          </Text>
        </section>
      )}
      <div className={styles.reviewGroups}>
        <section aria-label="Fleet and cargo">
          <Heading level={3} className={styles.reviewGroupHeading}>
            Fleet &amp; cargo
          </Heading>
          <dl className={styles.reviewFacts}>
            <div>
              <dt>Ships</dt>
              <dd className={styles.reviewManifest}>
                <ShipComposition ships={quote.intent.ships} />
              </dd>
            </div>
            <div>
              <dt>Cargo</dt>
              <dd className={styles.reviewCargo}>
                <ResourceSummary value={quote.intent.cargo} layout="stacked" />
                {cargoNote && <small>{cargoNote}</small>}
                <small>
                  Payload capacity{' '}
                  <ResourceNumber value={quote.maximum_payload} /> after fuel
                </small>
              </dd>
            </div>
          </dl>
        </section>
        <section aria-label="Flight schedule">
          <Heading level={3} className={styles.reviewGroupHeading}>
            Flight schedule
          </Heading>
          <dl className={styles.reviewFacts}>
            <div>
              <dt>Fuel</dt>
              <dd>
                <ResourceQuantity resource="deuterium" value={quote.fuel} />
              </dd>
            </div>
            <div>
              <dt>{fleetTimeLabels.arrival}</dt>
              <dd>
                <FleetPlanningTimestamp
                  event="arrival"
                  value={schedule.arrival}
                  now={now}
                />
              </dd>
            </div>
            {quote.holding && (
              <div>
                <dt>Prepaid holding</dt>
                <dd>
                  {flightDuration(quote.holding.duration_ms)} ·{' '}
                  <ResourceQuantity
                    resource="deuterium"
                    value={quote.holding.fuel}
                  />{' '}
                  included in fuel
                </dd>
              </div>
            )}
            <div>
              <dt>{fleetTimeLabels.return}</dt>
              <dd>
                {schedule.returnAt === null ? (
                  'One-way deployment'
                ) : (
                  <FleetPlanningTimestamp
                    event="return"
                    value={schedule.returnAt}
                    now={now}
                  />
                )}
              </dd>
            </div>
          </dl>
          <Text className={styles.reviewNote}>
            {group
              ? 'Your fleet waits for the shared arrival. Later joins may delay it further. Survivors return using this fleet’s original one-way flight time.'
              : missionReturnNote[mission]}
          </Text>
        </section>
      </div>
      {raidPlanning}
      {mission === 'Colonize' && colonyWarning && (
        <Text role="status">{colonyWarning}</Text>
      )}
      {mission === 'Espionage' && (
        <Text className={styles.reviewNote}>Probes carry fuel only.</Text>
      )}
      {reviewState.flightChanged && reviewed && (
        <Text role="status">
          {reviewed.fuel !== quote.fuel ? (
            <>
              Flight fuel changed from{' '}
              <ResourceQuantity resource="deuterium" value={reviewed.fuel} /> to{' '}
              <ResourceQuantity resource="deuterium" value={quote.fuel} />.
            </>
          ) : (
            'Flight terms changed. Review the updated flight.'
          )}
        </Text>
      )}
      {reviewState.state?.problem && (
        <Text role="alert" tone="danger">
          {reviewState.state.problem}{' '}
          <Button
            type="button"
            variant="secondary"
            onClick={() => void reviewState.refresh()}
          >
            Retry review
          </Button>
        </Text>
      )}
      {quote.bashing_warning && (
        <aside className={styles.reviewRisk} role="status">
          <strong className={styles.bashingLabel}>Bashing risk</strong>
          <div>
            Your fleets could exceed six qualifying attacks on this{' '}
            {destination.kind === 'moon' ? 'moon' : 'planet'} in 24 hours. A
            seventh hit that counts triggers a ban.
          </div>
          <Link
            {...routeTarget(universe, 'settings', body.id, 'support')}
            hash="bashing"
          >
            Read the bashing rule
          </Link>
        </aside>
      )}
      <div
        className={styles.actions}
        role={sending ? 'group' : undefined}
        aria-label={sending ? 'Fleet dispatch result' : undefined}
      >
        <QuoteAction
          className={styles.sendFleet}
          disabled={disabled}
          onClick={onSend}
        >
          {sending
            ? 'Sending fleet order…'
            : reviewState.flightChanged
              ? 'Confirm changes and launch'
              : dispatchSendLabel(quote.intent, destination)}
        </QuoteAction>
        {reviewState.flightChanged && (
          <Button
            type="button"
            variant="secondary"
            disabled={sending}
            onClick={onEdit}
          >
            Edit fleet
          </Button>
        )}
      </div>
    </QuotePanel>
  )
}
