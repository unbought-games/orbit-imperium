import type { components } from '../../contracts'

export type AllianceWar = components['schemas']['AllianceWar']
export type WarParty = AllianceWar['declarer']
export type WarPhase = 'notice' | 'active' | 'truce' | 'ended'

export function warPhase(war: AllianceWar, now: number): WarPhase {
  if (now >= war.truce_until) return 'ended'
  if (now >= war.ends_at) return 'truce'
  return now < war.starts_at ? 'notice' : 'active'
}

export function warOpponent(war: AllianceWar, alliance: string) {
  return war.declarer.id === alliance ? war.opponent : war.declarer
}

export function warEndLabel(war: AllianceWar) {
  if (war.end_reason === 'peace') return 'Peace accepted'
  if (war.end_reason === 'surrender' || war.end_reason === 'disbanded') {
    const party = war.ended_by === war.declarer.id ? war.declarer : war.opponent
    return `${party.name} ${war.end_reason === 'surrender' ? 'surrendered' : 'disbanded'}`
  }
  return 'War expired'
}
