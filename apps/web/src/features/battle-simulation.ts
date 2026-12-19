import type { components } from '../contracts'
import { combatForce, combatPerspective } from './combat-report-model'
import type { SimulationField } from './combat-simulation-model'
import type { SimulationAlly } from './simulation-allies'

export type Battle = components['schemas']['CombatPayload4']
type Participant = Battle['participants'][number]

export function canSimulateBattle(report: Battle, viewer?: string) {
  return (
    !report.moon_destruction?.moon_destroyed &&
    !!viewer &&
    report.participants.some((p) => p.owner === viewer)
  )
}

// A survivor list is sparse within one participant. No matching participant
// means no observation. Repaired defenses are separate from battle survivors.
function snapshot(report: Battle, participant: Participant) {
  const { rows, hasRecovery } = combatForce(
    participant,
    report.survivors,
    report.recovered,
  )
  const counts = new Map<string, string | null>()
  for (const row of rows) {
    let count = row.finish
    if (row.lost === null) count = null
    else if (row.kind === 'Defense' && row.lost > 0n) {
      count =
        !hasRecovery || row.permanent === null
          ? null
          : row.start! - row.permanent
    }
    if (participant.side === 'Attacker' && report.moon_destruction?.fleet_lost)
      count = 0n
    counts.set(row.key, count?.toString() ?? null)
  }
  return { counts, technology: participant.technology }
}
export type BattleForce = ReturnType<typeof snapshot>

export function battleSimulation(report: Battle, viewer: string) {
  const { side } = combatPerspective(report.participants, viewer)
  const attacking = side === 'Attacker'
  const attackers = report.participants.filter((p) => p.side === 'Attacker')
  const attacker = attacking
    ? attackers.find((p) => p.owner === viewer)
    : attackers[0]
  const defender = report.participants.find(
    (p) => p.side === 'Defender' && 'Stationed' in p.origin,
  )
  const allies: SimulationAlly[] = []
  const slots = { attacker: 0, defender: 0 }
  for (const participant of report.participants) {
    if (participant === attacker || participant === defender) continue
    const force = snapshot(report, participant)
    if ([...force.counts.values()].every((n) => n === '0')) continue
    const side = participant.side === 'Attacker' ? 'attacker' : 'defender'
    const slot = ++slots[side]
    allies.push({ side, slot, id: `battle-${side}-${slot}`, force })
  }
  return {
    attacking,
    origin: attacker?.location,
    targetKind: report.target_kind ?? defender?.location?.kind,
    targetName: report.target_name ?? defender?.location?.name,
    attacker: attacker && snapshot(report, attacker),
    defender: defender && snapshot(report, defender),
    allies,
  }
}

export function battleField(
  field: SimulationField,
  force?: BattleForce,
): SimulationField {
  const key = field.item && `${field.item.kind}:${field.item.id}`
  const level =
    field.technology === undefined
      ? undefined
      : force?.technology?.[field.technology]
  const value =
    key && force
      ? force.counts.has(key)
        ? force.counts.get(key)!
        : '0'
      : (level?.toString() ?? null)
  return { ...field, source: 'Battle', value }
}

export function unsupportedBattleForce(
  force: BattleForce | undefined,
  fields: SimulationField[],
) {
  return (
    !!force &&
    [...force.counts].some(
      ([key, count]) =>
        count !== '0' &&
        !fields.some((f) => f.item && key === `${f.item.kind}:${f.item.id}`),
    )
  )
}

export function battleFields(
  fields: SimulationField[],
  battle: ReturnType<typeof battleSimulation>,
) {
  return fields.map((field) => {
    if (field.side === 'attacker' && battle.attacking && !field.item)
      return field
    return battleField(field, battle[field.side])
  })
}
