import type { PlayerAlliances } from './player-alliance'
import {
  combatOutcome,
  combatPerspective,
  hasCombatLoot,
} from './combat-report-model'
import { playerLabel, type PlayerNames } from './player-label'
import { bodyIdentityLabel } from './body-identity-label'
import { formatDuration } from '../client-model/duration'
import type { components } from '../contracts'
import { coordinates, label } from '../ui/format'
import { formatWholeNumber } from '../ui/whole-number'
import { reportFleetSummary } from './report-fleet-summary'

type S = components['schemas']
type Preview = S['ReportPreview4']
export type ReportFact =
  | string
  | { unknown: string }
  | { resources: S['Resources']; label?: string; debris?: boolean }
function unitCount(
  observation: Extract<Preview, { kind: 'Espionage' }>['fleet'],
  kind: 'Ship' | 'Defense' | 'Missile',
) {
  if (observation?.visibility !== 'Known') return null
  return observation.value.reduce(
    (sum, unit) => (unit.item.kind === kind ? sum + BigInt(unit.count) : sum),
    0n,
  )
}

function countLabel(count: bigint, singular: string) {
  return `${formatWholeNumber(count)} ${singular}${count === 1n ? '' : 's'}`
}

/** Use the same observed counts in the mixed inbox, report filter and archive. */
export function reportListPreview(report: S['ReportHeader4']) {
  return projectReportPreview(report.preview)
}

export function reportPreview(preview: Preview | undefined) {
  const { strength, ...summary } = projectReportPreview(preview)
  if (preview?.kind === 'Espionage') {
    summary.facts.push(...strength)
    const missiles = unitCount(preview.defenses, 'Missile')
    if (missiles !== null && missiles > 0n)
      summary.facts.push(countLabel(missiles, 'missile'))
    if (preview.counterespionage?.detected) summary.facts.push('Detected')
  }
  return summary
}

/** Derive facts only from this recipient's historical observation. */
function projectReportPreview(preview: Preview | undefined): {
  location: string
  coordinates?: S['Coordinates']
  targetKind?: 'moon'
  facts: ReportFact[]
  strength: ReportFact[]
} {
  const strength: ReportFact[] = []
  if (!preview) return { location: '', facts: [], strength }
  const facts: ReportFact[] = []
  let at: S['Coordinates'] | undefined
  let identity = ''
  switch (preview.kind) {
    case 'DevelopmentQueueCleared':
      facts.push(
        `${label(preview.item.id)} · Level ${preview.target_level}`,
        `${preview.cleared} waiting ${preview.cleared === 1 ? 'order' : 'orders'} cleared`,
      )
      break
    case 'SiteEncounter':
      at = preview.coordinates
      identity = 'Personal NPC site'
      if (preview.loot)
        facts.push({ resources: preview.loot, label: 'Loot aboard' })
      if (preview.debris)
        facts.push({
          resources: preview.debris,
          label: 'Debris · cannot collect',
          debris: true,
        })
      break
    case 'Phalanx':
      at = preview.target.coordinates
      facts.push({
        resources: { metal: '0', crystal: '0', deuterium: preview.cost },
        label: 'Scan cost',
      })
      break
    case 'MoonFleetRedirected':
    case 'MoonTargetLost':
      at = preview.coordinates
      facts.push(label(preview.mission))
      break
    case 'MoonDestroyed':
    case 'MoonCreated':
      at = preview.coordinates
      identity = 'Moon'
      facts.push(`${preview.diameter_km.toLocaleString()} km diameter`)
      break
    case 'MissileImpact':
      at = preview.target
      facts.push(
        preview.outcome === 'NoTarget'
          ? 'Target unavailable'
          : `${preview.intercepted ?? '0'} intercepted · ${preview.penetrating ?? '0'} penetrated`,
      )
      if (preview.destroyed)
        facts.push(
          `${Object.values(preview.destroyed).reduce((n, v) => n + BigInt(v), 0n)} defenses permanently destroyed`,
        )
      break
    case 'Espionage': {
      at = preview.target?.coordinates
      identity = bodyIdentityLabel(preview.target?.name, preview.target?.kind)
      if (preview.resources?.visibility === 'Known')
        facts.push({ resources: preview.resources.value })
      else if (preview.resources?.visibility === 'Unknown')
        facts.push({ unknown: 'Resources' })
      const ships = unitCount(preview.fleet, 'Ship')
      const defenses = unitCount(preview.defenses, 'Defense')
      if (ships !== null) strength.push(countLabel(ships, 'ship'))
      else if (preview.fleet?.visibility === 'Unknown')
        strength.push({ unknown: 'Ships' })
      if (defenses !== null) strength.push(countLabel(defenses, 'defense'))
      else if (preview.defenses?.visibility === 'Unknown')
        strength.push({ unknown: 'Defenses' })
      break
    }
    case 'Returned':
    case 'Recalled':
    case 'MissionFailed':
    case 'Deployed':
      at =
        preview.kind === 'Returned' || preview.kind === 'Recalled'
          ? preview.origin_coordinates
          : preview.destination_coordinates
      if (preview.ships) facts.push(reportFleetSummary(preview.ships))
      if (preview.cargo)
        facts.push(
          Object.values(preview.cargo).some((n) => BigInt(n) > 0n)
            ? { resources: preview.cargo, label: 'Cargo' }
            : 'No cargo',
        )
      break
    case 'Harvested':
      at = preview.destination_coordinates
      if (preview.ships) facts.push(reportFleetSummary(preview.ships))
      facts.push(
        preview.harvested
          ? { resources: preview.harvested, label: 'Harvested', debris: true }
          : 'Harvested amount unavailable',
      )
      break
    case 'Combat':
      at = preview.target
      identity = bodyIdentityLabel(preview.target_name, preview.target_kind)
      if (preview.moon_destruction) {
        facts.push(
          preview.moon_destruction.moon_destroyed
            ? 'Moon destroyed'
            : 'Moon survived',
        )
        facts.push(
          preview.moon_destruction.fleet_lost
            ? 'Attacking fleet lost'
            : 'Attacking fleet escaped',
        )
      }
      if (preview.loot && hasCombatLoot(preview.outcome, preview.loot))
        facts.push({ resources: preview.loot, label: 'Loot' })
      if (
        preview.debris &&
        Object.values(preview.debris).some((n) => BigInt(n) > 0n)
      )
        facts.push({ resources: preview.debris, label: 'Debris', debris: true })
      break
    case 'ContactLost':
      at = preview.target
      if (preview.own_lost_ships)
        facts.push(`Lost: ${reportFleetSummary(preview.own_lost_ships)}`)
      if (
        preview.own_cargo_loss &&
        Object.values(preview.own_cargo_loss).some((n) => BigInt(n) > 0n)
      )
        facts.push({ resources: preview.own_cargo_loss, label: 'Cargo lost' })
      break
    case 'Delivered':
      at = preview.target
      if (preview.cargo) facts.push({ resources: preview.cargo })
      break
    case 'SpyContact':
      at = preview.target
      if (preview.origin)
        facts.push(`From ${coordinates({ coordinates: preview.origin })}`)
      if (preview.detected !== undefined)
        facts.push(preview.detected ? 'Detected' : 'Undetected')
      break
    case 'PlanetAbandoned':
      at = preview.coordinates
      break
    case 'Colonized':
    case 'ColonizationFailed':
      at = preview.destination_coordinates
      break
  }
  return {
    location: at
      ? [identity, coordinates({ coordinates: at })].filter(Boolean).join(' · ')
      : identity,
    coordinates: at,
    ...(preview.kind === 'MoonCreated' ||
    preview.kind === 'MoonDestroyed' ||
    preview.kind === 'MoonFleetRedirected' ||
    preview.kind === 'MoonTargetLost' ||
    (preview.kind === 'Returned' || preview.kind === 'Recalled'
      ? preview.origin_kind === 'Moon'
      : 'target_kind' in preview && preview.target_kind === 'Moon') ||
    (preview.kind === 'Espionage' && preview.target?.kind === 'Moon')
      ? { targetKind: 'moon' as const }
      : {}),
    facts,
    strength,
  }
}

export function reportAge(observedAt: number, now: number): string {
  const minutes = Math.floor(Math.max(0, now - observedAt) / 60000)
  return minutes < 1 ? 'Just now' : `${formatDuration(minutes * 60000)} ago`
}

export const reportKindLabel = (kind: string) =>
  kind === 'Returned'
    ? 'Fleet Returned'
    : kind === 'SiteEncounter'
      ? 'NPC encounter'
      : label(kind)

export function reportListTitle(report: S['ReportHeader4'], viewer?: string) {
  const preview = report.preview
  if (preview?.kind === 'SiteEncounter')
    return combatOutcome(preview.outcome, 'Attacker')
  if (preview?.kind === 'Combat' && preview.outcome) {
    const { side } = combatPerspective(preview.participants, viewer)
    return combatOutcome(preview.outcome, side)
  }
  return { title: reportKindLabel(report.kind), symbol: '', tone: 'neutral' }
}

/** Names resolve only IDs already exposed by this recipient's historical preview. */
export function reportListIdentity(
  preview: Preview | undefined,
  viewer?: string,
  names?: PlayerNames,
  alliances?: PlayerAlliances,
  profiles?: Readonly<Record<string, { kind?: 'human' | 'bot' }>>,
): string {
  if (!preview) return ''
  let owners: string[] = []
  let body = ''
  if (preview.kind === 'Espionage') {
    if (preview.target) owners = [preview.target.owner]
    body = bodyIdentityLabel(preview.target?.name, preview.target?.kind)
  } else if (preview.kind === 'Combat') {
    const { side, bothSides } = combatPerspective(preview.participants, viewer)
    owners = bothSides
      ? []
      : (preview.participants ?? [])
          .filter((p) => (side ? p.side !== side : p.side === 'Defender'))
          .map((p) => p.owner)
    body = bodyIdentityLabel(preview.target_name, preview.target_kind)
  }
  return [
    ...[...new Set(owners)]
      .filter((owner) => names?.[owner]?.trim())
      .map((owner) =>
        [
          playerLabel(owner, names),
          profiles?.[owner]?.kind === 'bot' ? 'Bot' : '',
          alliances?.[owner] ? `[${alliances[owner].tag}]` : '',
        ]
          .filter(Boolean)
          .join(' '),
      ),
    body,
  ]
    .filter(Boolean)
    .join(' · ')
}

/** Names belong to the observation, so renames never rewrite report history. */
export function deliveryRoute(preview: Preview | undefined): string {
  if (preview?.kind !== 'Delivered') return ''
  const endpoint = (
    name: string | undefined,
    at: S['Coordinates'] | undefined,
  ) =>
    [
      name?.trim(),
      at ? coordinates({ coordinates: at }) : 'Location unavailable',
    ]
      .filter(Boolean)
      .join(' ')
  return `${endpoint(preview.origin_name, preview.origin)} → ${endpoint(preview.target_name, preview.target)}`
}
