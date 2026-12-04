import { gameplayBanMessage } from './gameplay-ban'
import type { components } from '../contracts'
import { positionAstrophysics } from './colonization'
type S = components['schemas']
export type CoordinateField = 'galaxy' | 'system' | 'position'

export function dispatchQuantity(value: string | undefined): string {
  if (value === undefined || value.trim() === '') return '0'
  if (!/^[0-9]+$/.test(value))
    throw Error('Enter whole nonnegative cargo and ship counts.')
  // Normalize strings without rounding counts beyond Number.MAX_SAFE_INTEGER.
  return value.replace(/^0+(?=\d)/, '')
}

export function parsePastedCoordinates(
  text: string,
): Record<CoordinateField, string> | null {
  const trimmed = text.replace(/^[\s[\]()]+|[\s[\]()]+$/g, '')
  const match = trimmed.match(
    /^(\d+)(?:\s*[:,/]\s*|\s+)(\d+)(?:\s*[:,/]\s*|\s+)(\d+)$/,
  )
  if (!match) return null
  // Keep strings intact for range validation, including values beyond safe integers.
  const [galaxy, system, position] = match
    .slice(1)
    .map((value) => value.replace(/^0+(?=\d)/, ''))
  return { galaxy, system, position }
}

export function coordinateErrors(
  values: Record<CoordinateField, string>,
  settings: Pick<
    S['BoundSettings4'],
    'galaxies' | 'systems_per_galaxy' | 'positions_per_system'
  > | null,
): Record<CoordinateField, string> {
  const limits = {
    galaxy: settings?.galaxies,
    system: settings?.systems_per_galaxy,
    position: settings?.positions_per_system,
  }
  const error = (field: CoordinateField) => {
    const value = values[field]
    const max = limits[field]
    if (!/^[1-9][0-9]*$/.test(value) || !Number.isSafeInteger(Number(value)))
      return `Enter a whole ${field} number${max ? ` from 1 to ${max}` : ' greater than 0'}.`
    if (max !== undefined && Number(value) > max)
      return `Enter a ${field} number from 1 to ${max}.`
    return ''
  }
  return {
    galaxy: error('galaxy'),
    system: error('system'),
    position: error('position'),
  }
}

/** An observation binds its original body selection, not later edits to the form. */
export function dispatchObservationError(
  observation: {
    coordinates: S['Coordinates']
    target?: S['MissionDestination4']
  } | null,
  selection: S['DestinationSelection4'],
  destination: S['MissionDestination4'],
): string {
  if (
    !observation?.target ||
    selection.coordinates.galaxy !== observation.coordinates.galaxy ||
    selection.coordinates.system !== observation.coordinates.system ||
    selection.coordinates.position !== observation.coordinates.position
  )
    return ''
  const target = observation.target
  if (target.type === 'Debris' && selection.type === 'DebrisAt')
    return destination.type === 'Debris' &&
      destination.field_identity === target.field_identity
      ? ''
      : 'The debris field changed. Choose a current field in Galaxy.'
  if (target.type === 'EmptyPosition' && selection.type === 'EmptyPositionAt')
    return destination.type === 'EmptyPosition' &&
      destination.slot_revision === target.slot_revision
      ? ''
      : 'The position changed. Choose a current position in Galaxy.'
  if (
    target.type !== 'Body' ||
    selection.type !== 'BodyAt' ||
    selection.kind !== target.expected_kind
  )
    return ''
  return destination.type !== 'Body' ||
    destination.id !== target.id ||
    destination.expected_owner !== target.expected_owner ||
    destination.expected_kind !== target.expected_kind
    ? 'The observed target has changed. Choose a current target in Galaxy.'
    : ''
}

export function destinationError(
  mission: S['FleetIntent4']['mission'],
  destination: S['MissionDestination4'],
  player: string,
  origin: string,
): string {
  if (
    mission === 'DestroyMoon' &&
    (destination.type !== 'Body' ||
      destination.expected_kind !== 'Moon' ||
      destination.expected_owner === player)
  )
    return 'Choose another player’s moon for destruction.'
  if (destination.type !== 'Body') return ''
  if (mission === 'Colonize')
    return 'This position is occupied. Choose an empty position.'
  if (mission === 'Hold' && destination.expected_owner === player)
    return 'Hold requires another player’s planet or moon. Choose an ally or accepted friend.'
  if (mission === 'Deploy' && destination.expected_owner !== player)
    return 'Deploy requires another planet or moon that you own.'
  if (
    destination.expected_owner === player &&
    (mission === 'Attack' || mission === 'Espionage')
  )
    return mission === 'Attack'
      ? 'You cannot attack your own planet. Choose another player’s planet, or use Transport to send resources to another of your planets.'
      : 'You cannot spy on your own planet. Choose another player’s planet.'
  if (destination.id === origin)
    return 'This is your departure planet. Choose a different destination.'
  return ''
}

const messages: Partial<Record<S['GameError4'], string>> = {
  GateCooling:
    'One of these Jump Gates is cooling down. Wait until both are ready.',
  AttackGroupClosed: 'This attack group is closed to new fleets.',
  AttackGroupFull: 'This group has reached its player or fleet limit.',
  AttackGroupTooLate:
    'This fleet would arrive too late. Increase speed, choose faster ships, or launch from a closer planet.',
  HoldingUnavailable:
    'Holding requires another player in your alliance or accepted friends. The host must permit it; supply also requires a fleet still defending here.',
  DepotBudgetExceeded:
    'This Depot’s rolling-hour supply budget is exhausted. Reduce the amount or wait for budget to become available.',
  ExtensionTooSmall:
    'This fuel amount grants less than one millisecond. Supply a larger amount.',
  PrerequisiteMissing:
    'Your empire does not meet the requirements for this mission. Check your research and review again.',
  PositionOccupied: 'This position is occupied. Choose an empty position.',
  BeginnerProtected:
    'Beginner protection prevents this mission between these players. Choose another target. Protection depends on both players’ strength and activity; review checks it again.',
  TargetVacation:
    'This player is in vacation mode. Choose another target or try again after they return.',
  ActorBanned: gameplayBanMessage,
  ActorVacation:
    'You are in vacation mode. Leave vacation mode before sending a fleet.',
  ActorDraining: 'Your account is being removed and cannot send new fleets.',
  PolicyUnavailable:
    'Mission eligibility could not be checked. Try reviewing again after reconnecting.',
  PresenceUnavailable:
    'Your activity could not be confirmed. Reconnect and review the mission again.',
  QuoteChanged:
    'The destination or fleet terms have changed. Review the mission again before sending.',
  NotFound:
    'The destination is no longer available. Check the coordinates or choose a current target in Galaxy.',
  NotOwned:
    'The departure planet or ships are no longer yours. Choose a current departure planet and review again.',
  InvalidInput:
    'This mission is not valid. Check the destination, select ships suitable for the mission, and review again.',
  NumericRange:
    'One of the entered amounts is too large. Reduce the ship or cargo amounts and review again.',
  InsufficientMissiles:
    'Not enough completed missiles are available on this planet.',
  OutOfRange:
    'The target must be within missile range in the same galaxy. Research Impulse Drive to increase range.',
  SiloBusy:
    'Missile production is unavailable while the silo is being demolished.',
  InsufficientShips:
    'These ships are no longer available. Update your fleet selection and review again.',
  InsufficientResources:
    'There are not enough resources for cargo and fuel. Reduce the cargo or fleet and review again.',
  NoFleetSlot:
    'All fleet slots are occupied. Wait for a fleet to return before trying again.',
  CargoCapacity:
    'The fleet cannot carry this cargo and fuel. Add cargo ships or reduce the cargo.',
  NoHarvestTarget:
    'There is no available debris field here. Choose a current debris field in Galaxy.',
  UnavailableContent:
    'This mission is unavailable in this universe. Choose another mission.',
}

export function dispatchFailure(
  error: unknown,
  intent?: S['FleetIntent4'],
): string {
  const code =
    typeof error === 'string'
      ? error
      : error instanceof Error
        ? error.message
        : ''
  if (
    code === 'PrerequisiteMissing' &&
    intent?.mission === 'Colonize' &&
    intent.destination.type === 'EmptyPosition'
  ) {
    const required = positionAstrophysics(
      intent.destination.coordinates.position,
    )
    if (required !== null)
      return `Astrophysics level ${required} is required for this position.`
  }
  if (code === 'InvalidInput' && intent) {
    const ownError = destinationError(
      intent.mission,
      intent.destination,
      intent.ships[0]?.owner ?? '',
      intent.origin,
    )
    if (ownError) return ownError
  }
  return (
    messages[code as S['GameError4']] ??
    'Unable to validate this mission. Check your connection and review again.'
  )
}

/** A current estimate explains affordability; the server still authorizes launch. */
export function dispatchResourceProblem(
  available: S['Resources'],
  cargo: S['Resources'],
  fuel: string,
): string {
  if (BigInt(available.deuterium) < BigInt(fuel))
    return 'Not enough deuterium for fuel. Reduce the fleet or speed, or supply more deuterium at the origin.'
  if (BigInt(cargo.deuterium) + BigInt(fuel) > BigInt(available.deuterium))
    return 'Not enough deuterium for cargo and flight fuel. Use Max deuterium or enter a smaller deuterium cargo.'
  if (
    BigInt(cargo.metal) > BigInt(available.metal) ||
    BigInt(cargo.crystal) > BigInt(available.crystal)
  )
    return 'Not enough resources for the selected cargo. Reduce the metal or crystal cargo.'
  return ''
}

/** Attack availability can differ from espionage availability in the active rules. */
export function observedMissionWarning(
  mission: S['Mission4'],
  target?: Pick<S['PublicBody4'], 'attack_blocker' | 'espionage_eligible'>,
): string {
  if (
    (mission === 'Attack' || mission === 'DestroyMoon') &&
    target?.attack_blocker
  )
    return dispatchFailure(target.attack_blocker)
  if (mission === 'Espionage' && target && !target.espionage_eligible) {
    return target.attack_blocker &&
      target.attack_blocker !== 'UnavailableContent'
      ? dispatchFailure(target.attack_blocker)
      : 'Espionage is not eligible for this target in the current observation. Review checks it again.'
  }
  return ''
}
