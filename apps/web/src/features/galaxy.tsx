import { MissionLink } from './salvage/log-link'
import { probePreferenceReason } from '../client-model/player-preferences'
import { usePlayerPreferences } from '../shell/player-preferences-context'
import { scanTargetBlocker } from './phalanx-model'
import { PhalanxAction } from './phalanx-action'
import { publicMoonBody } from './galaxy-body'
import { useProfileSource } from '../shell/player-profiles-context'
import { PlayerName } from './player-name'
import { playerLabel } from './player-label'
import { Button } from '../ui/button'
import { useOpening } from './opening/use-opening'
import { Wormhole } from './opening/wormhole'
import { ErrorDetails } from '../ui/error-details'
import { ErrorBannerMessage } from '../ui/error-banner'
import { GalaxyNavigation } from './galaxy-navigation'
import styles from './galaxy.module.css'
import { useEffect, useRef, useState } from 'react'
import { useNavigate, useSearch } from '@tanstack/react-router'
import { galaxyTarget } from '../shell/galaxy-location'
import type { components } from '../contracts'
import type { Coordinator } from '../client-model/coordinator'
import type { DispatchDraft } from './missions'
import { GalaxyHarvestAction } from './galaxy-harvest-action'
import { MissileLaunchAction } from './missile-launch-action'
import { GalaxyPosition, GalaxyPositionSkeleton } from './galaxy-position'
import { galaxyMissionCapabilities } from './galaxy-mission-actions'
import { colonizationStatus } from '../client-model/colonization'
import { FleetSlots } from './fleet-slots'
import {
  currentServerTime,
  activeGameplayBanUntil,
  occupiedFleetSlots,
} from '../client-model/game-projection'
import { galaxyFlights } from '../client-model/galaxy-fleets'
import { useGalaxyEspionage } from './use-galaxy-espionage'
import { BodyAppearanceContext } from './body-appearance'
import { useTutorial } from './tutorial/use-tutorial'
import { GalaxySite } from './tutorial/galaxy-sites'
import { sitesAtPosition, siteLocation } from './tutorial/galaxy-sites-model'
type System = components['schemas']['GalaxySystem4']
export function Galaxy({
  model,
  universe,
  origin,
  onDraft,
}: {
  model: Coordinator
  universe: string
  origin: string
  onDraft: (
    coordinates: components['schemas']['Coordinates'],
    mission: DispatchDraft['mission'],
    targetKind?: DispatchDraft['targetKind'],
  ) => void
}) {
  const preferences = usePlayerPreferences()
  const probeCount = preferences.preferences?.galaxy_probe_count
  const preferenceReason = probePreferenceReason(preferences)
  const espionage = useGalaxyEspionage(
    model,
    origin,
    probeCount ?? '1',
    preferenceReason,
  )
  const banUntil = activeGameplayBanUntil(espionage.state)
  const tutorial = useTutorial()
  const [harvestSelection, setHarvestSelection] = useState<{
    field: string
    galaxy: number
    system: number
    position: number
    origin: string
    key: number
  } | null>(null)
  const harvestOpener = useRef<HTMLElement | null>(null)
  const [harvestOpen, setHarvestOpen] = useState(false)
  const originBody = model.view?.bodies.find((body) => body.id === origin)
  const home = originBody?.coordinates
  const scansEnabled = model.view?.capabilities.some(
    (capability) =>
      capability.capability === 'ScanPlanet' && capability.enabled,
  )
  const slotCount = model.settings?.positions_per_system ?? 15
  const search = useSearch({ strict: false })
  const navigate = useNavigate()
  const galaxy = search.galaxy ?? home?.galaxy ?? 1
  const system = search.system ?? home?.system ?? 1
  const position = search.position
  const seasonalMap =
    model.view?.protocol === 4 && model.settings?.systems_per_galaxy === 100
  const address101 =
    seasonalMap &&
    galaxy === 1 &&
    system === 101 &&
    position === undefined &&
    !search.site &&
    !search.target
  const opening = useOpening(model.binding, seasonalMap, address101)
  const wormhole = address101 && opening.open
  const valid =
    galaxy <= (model.settings?.galaxies ?? 1) &&
    system <= (model.settings?.systems_per_galaxy ?? 5) &&
    (position === undefined || position <= slotCount)
  const browse = (galaxy: number, system: number) =>
    void navigate({
      ...galaxyTarget(universe, origin, { galaxy, system }),
      resetScroll: false,
    })
  const [result, setResult] = useState<{
    data: System | null
    failure: { galaxy: number; system: number } | null
  }>({ data: null, failure: null })
  const [retry, setRetry] = useState(0)
  useEffect(() => {
    if (!valid) return
    let current = true
    // Fleet revisions refresh the current system in place. Only navigation
    // discards its rows, so open actions and keyboard focus survive updates.
    setResult((previous) => ({
      data:
        previous.data?.galaxy === galaxy && previous.data.system === system
          ? previous.data
          : null,
      failure: null,
    }))
    const failed = () => {
      if (current)
        setResult((previous) => ({ ...previous, failure: { galaxy, system } }))
    }
    void model.world({ type: 'Galaxy', galaxy, system }).then((value) => {
      if (!current) return
      if (value && 'positions' in value)
        setResult({ data: value, failure: null })
      else failed()
    }, failed)
    return () => {
      current = false
    }
  }, [
    model,
    galaxy,
    system,
    valid,
    model.view?.viewer_revision,
    banUntil,
    retry,
  ])
  // A response for a previous system must never supply actionable rows.
  const data =
    valid && result.data?.galaxy === galaxy && result.data.system === system
      ? result.data
      : null
  const failed =
    result.failure?.galaxy === galaxy && result.failure.system === system
  const loading = valid && !data && !failed
  const loaded = !!data
  useEffect(() => {
    if (loaded && position !== undefined && !search.site) {
      const target = document.getElementById(`position-${position}`)
      // Focus the destination so the shell's deferred heading scroll cannot
      // hide a position selected within an already loaded system.
      target?.focus({ preventScroll: true })
      target?.scrollIntoView({ block: 'center' })
    }
  }, [loaded, galaxy, system, position, search.site])
  const harvestPosition =
    harvestSelection?.origin === origin
      ? data?.positions.find(
          (entry) =>
            entry.debris?.field_identity === harvestSelection.field &&
            entry.coordinates.galaxy === harvestSelection.galaxy &&
            entry.coordinates.system === harvestSelection.system &&
            entry.coordinates.position === harvestSelection.position,
        )
      : undefined
  const harvestContextLost =
    !!harvestSelection &&
    (!valid ||
      harvestSelection.origin !== origin ||
      harvestSelection.galaxy !== galaxy ||
      harvestSelection.system !== system ||
      (!!data && !harvestPosition))
  useEffect(() => {
    if (harvestContextLost) {
      // Navigation/depletion ends this interaction; returning must require a
      // new explicit action rather than remounting a previously open form.
      setHarvestOpen(false)
      setHarvestSelection(null)
    }
  }, [harvestContextLost])
  const draft = (
    coordinates: components['schemas']['Coordinates'],
    mission: DispatchDraft['mission'],
    opener?: HTMLElement | null,
    targetKind?: DispatchDraft['targetKind'],
  ) => {
    if (mission === 'Harvest') {
      const position = data?.positions.find(
        (entry) =>
          entry.coordinates.position === coordinates.position &&
          entry.coordinates.galaxy === coordinates.galaxy &&
          entry.coordinates.system === coordinates.system,
      )
      if (position?.debris) {
        harvestOpener.current = opener ?? null
        const field = position.debris.field_identity
        setHarvestSelection((previous) => ({
          field,
          ...coordinates,
          origin,
          key: (previous?.key ?? 0) + 1,
        }))
        setHarvestOpen(true)
        return
      }
    }
    onDraft(coordinates, mission, targetKind)
  }
  const missions = galaxyMissionCapabilities(model.view)
  useProfileSource(
    data ? { type: 'Galaxy', galaxy: data.galaxy, system: data.system } : null,
    model.view?.viewer_revision,
  )
  return (
    <section className={styles.screen} aria-label="Galaxy browser">
      <GalaxyNavigation
        galaxy={galaxy}
        system={system}
        galaxies={model.settings?.galaxies ?? 1}
        systems={model.settings?.systems_per_galaxy ?? 5}
        wormholeOpen={opening.open}
        atObservation={address101}
        browse={browse}
        fleetSlots={
          espionage.state.view?.protocol === 4 && (
            <FleetSlots
              className={styles.slots}
              used={occupiedFleetSlots(espionage.state)}
              total={espionage.state.view.missions.fleet_slots}
            />
          )
        }
      />
      {wormhole && <Wormhole salvage={opening.salvage} />}
      {opening.failure && (address101 || (galaxy === 1 && system === 100)) && (
        <ErrorBannerMessage>
          <p role="alert">
            {opening.failure.operation === 'discover'
              ? 'Your visit could not be confirmed. Try sending the observation again.'
              : 'The outer system signal could not be checked. Try reconnecting.'}
          </p>
          <ErrorDetails report={opening.failure.report} />
          <Button variant="secondary" onClick={opening.retry}>
            Retry signal
          </Button>
        </ErrorBannerMessage>
      )}
      {address101 && opening.loading && (
        <p role="status">Checking the signal…</p>
      )}
      {!valid &&
        !(address101 && (wormhole || opening.loading || opening.failure)) && (
          <p role="alert">These coordinates are outside this universe.</p>
        )}
      {valid && failed && (
        <div className={styles.error}>
          <p role="alert">Galaxy unavailable. Try again after reconnecting.</p>
          <Button variant="secondary" onClick={() => setRetry((n) => n + 1)}>
            Retry loading galaxy
          </Button>
        </div>
      )}
      {loading && (
        <p role="status" className={styles.srOnly}>
          Loading system…
        </p>
      )}
      {(data?.salvage_open || (wormhole && opening.salvage)) && (
        <MissionLink
          universe={universe}
          origin={origin}
          map={{ galaxy, system }}
        />
      )}
      {valid && tutorial.error && (
        <div className={tutorial.data ? styles.loading : styles.error}>
          <p role={tutorial.data ? 'status' : 'alert'}>
            {tutorial.data
              ? 'Personal site updates are delayed. Showing the last received information.'
              : 'Personal sites unavailable. Your other Galaxy locations are still available.'}
          </p>
          <Button variant="secondary" onClick={tutorial.retry}>
            Retry personal sites
          </Button>
        </div>
      )}
      {valid &&
        search.site &&
        !tutorial.error &&
        !tutorial.loading &&
        tutorial.data &&
        !tutorial.data.sites.some((site) => {
          const location = siteLocation(site)
          return (
            location.site === search.site &&
            location.galaxy === galaxy &&
            location.system === system &&
            (position === undefined || location.position === position)
          )
        }) && (
          <p role="status">
            This personal site is not available at this location.
          </p>
        )}
      {(loading || data) && (
        <BodyAppearanceContext.Provider value={data?.body_appearances ?? {}}>
          <section
            className={styles.positions}
            aria-label="Galaxy positions"
            aria-busy={loading}
          >
            <ul className={styles.positionList}>
              {(data?.positions ?? Array<null>(slotCount).fill(null)).map(
                (position, index) => {
                  const coordinates = position?.coordinates ?? {
                    galaxy,
                    system,
                    position: index + 1,
                  }
                  const selected =
                    coordinates.position === search.position && !search.site
                  return (
                    <li
                      id={`position-${coordinates.position}`}
                      tabIndex={-1}
                      aria-current={selected ? 'location' : undefined}
                      className={selected ? styles.selectedPosition : undefined}
                      key={`${galaxy}:${system}:${coordinates.position}`}
                    >
                      {position && data ? (
                        <GalaxyPosition
                          position={position}
                          readOnly={banUntil !== null}
                          scanAction={
                            scansEnabled &&
                            position.body?.kind === 'Planet' &&
                            position.body.owner !== model.binding?.player
                              ? {
                                  disabled: !!scanTargetBlocker(
                                    originBody,
                                    position,
                                    model.binding?.player,
                                  ),
                                  render: (presentation) => (
                                    <PhalanxAction
                                      model={model}
                                      origin={origin}
                                      position={position}
                                      universe={universe}
                                      {...presentation}
                                    />
                                  ),
                                }
                              : undefined
                          }
                          missileAction={
                            originBody?.kind === 'Planet' &&
                            position.body &&
                            position.body.owner !== model.binding?.player &&
                            model.view?.capabilities.some(
                              (c) => c.capability === 'Missiles' && c.enabled,
                            )
                              ? (presentation) => (
                                  <MissileLaunchAction
                                    key={`${origin}:${position.body?.id}:${position.body?.owner}`}
                                    model={model}
                                    origin={origin}
                                    position={position}
                                    {...presentation}
                                  />
                                )
                              : undefined
                          }
                          playerNames={data.player_names}
                          playerIdentity={
                            position.body ? (
                              <PlayerName
                                truncate
                                showInsignia
                                player={position.body.owner}
                                names={data.player_names}
                                fallback={playerLabel(
                                  position.body.owner,
                                  data.player_names,
                                )}
                              />
                            ) : undefined
                          }
                          player={model.binding?.player}
                          missions={missions}
                          origin={origin}
                          colony={colonizationStatus(
                            model.view,
                            position.coordinates.position,
                          )}
                          onDraft={draft}
                          flights={galaxyFlights(espionage.state, position)}
                          now={currentServerTime(espionage.state)}
                          espionage={
                            position.body
                              ? espionage.forTarget(
                                  position.body,
                                  position.coordinates,
                                )
                              : undefined
                          }
                          moonEspionage={
                            publicMoonBody(position)
                              ? espionage.forTarget(
                                  publicMoonBody(position)!,
                                  position.coordinates,
                                )
                              : undefined
                          }
                        />
                      ) : (
                        <GalaxyPositionSkeleton at={coordinates} />
                      )}
                      {sitesAtPosition(tutorial.data, coordinates).map(
                        (site) => (
                          <GalaxySite
                            key={site.site.destination.selection.id}
                            site={site}
                            origin={origin}
                            expanded={
                              search.site === site.site.destination.selection.id
                            }
                            onToggle={() =>
                              void navigate({
                                ...galaxyTarget(
                                  universe,
                                  origin,
                                  search.site ===
                                    site.site.destination.selection.id
                                    ? { galaxy, system }
                                    : siteLocation(site),
                                ),
                                resetScroll: false,
                              })
                            }
                          />
                        ),
                      )}
                    </li>
                  )
                },
              )}
            </ul>
          </section>
        </BodyAppearanceContext.Provider>
      )}
      {harvestSelection && harvestPosition && (
        <GalaxyHarvestAction
          key={harvestSelection.key}
          model={model}
          returnFocusRef={harvestOpener}
          origin={origin}
          position={harvestPosition}
          open={harvestOpen}
          onClose={() => setHarvestOpen(false)}
          onCustomize={() => {
            setHarvestOpen(false)
            onDraft(harvestPosition.coordinates, 'Harvest')
          }}
        />
      )}
    </section>
  )
}
