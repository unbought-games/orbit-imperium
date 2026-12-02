import type {
  SimulationField,
  SimulationInputs,
} from './combat-simulation-model'
import {
  simulationInputs,
  simulationUnitLimit,
  simulationUnitLimitLabel,
} from './combat-simulation-model'
export type SimulationAlly = {
  id: string
  side: 'attacker' | 'defender'
  slot: number
}

// Slots identify disclosure preferences across sessions. An ally keeps its slot
// when another fleet leaves, while its unique draft ID keeps edits isolated.
export function nextAllySlot(
  allies: SimulationAlly[],
  side: SimulationAlly['side'],
) {
  const taken = new Set(
    allies.filter((ally) => ally.side === side).map((ally) => ally.slot),
  )
  let slot = 1
  while (taken.has(slot)) slot++
  return slot
}
export function allyFields(
  base: SimulationField[],
  ally: SimulationAlly,
): SimulationField[] {
  return base
    .filter(
      (f) =>
        f.side === 'attacker' && (!f.hyperspace || ally.side === 'attacker'),
    )
    .map((f) => ({
      ...f,
      side: ally.side,
      key: `${ally.id}:${f.key}`,
      available: undefined,
      value: f.item ? '0' : null,
      source: 'Plan',
    }))
}
export function withSimulationAllies(
  prepared: ReturnType<typeof simulationInputs>,
  base: SimulationField[],
  allies: SimulationAlly[],
  edits: Record<string, string>,
): ReturnType<typeof simulationInputs> {
  if (!prepared.inputs || !allies.length) return prepared
  const inputs: SimulationInputs = {
    ...prepared.inputs,
    attacking_allies: [],
    defending_allies: [],
  }
  for (const ally of allies) {
    const fields = allyFields(base, ally).map((f) => ({
      ...f,
      side: 'attacker' as const,
    }))
    const parsed = simulationInputs(fields, edits)
    if (!parsed.inputs)
      return { inputs: null, error: `Allied fleet: ${parsed.error}` }
    inputs[
      ally.side === 'attacker' ? 'attacking_allies' : 'defending_allies'
    ]!.push(parsed.inputs.attacker)
  }
  const forces = [
    inputs.attacker,
    inputs.defender,
    ...inputs.attacking_allies!,
    ...inputs.defending_allies!,
  ]
  if (
    forces.reduce((n, f) => n + f.units.reduce((n, u) => n + u.count, 0), 0) >
    simulationUnitLimit
  )
    return {
      inputs: null,
      error: `Keep all fleets combined to ${simulationUnitLimitLabel} units or fewer.`,
    }
  return { inputs, error: null }
}
export function combinedSimulationUnits(
  inputs: SimulationInputs | null,
  side: 'attacker' | 'defender',
  fields?: SimulationField[],
) {
  if (!inputs) return []
  const forces = [
    inputs[side],
    ...(inputs[side === 'attacker' ? 'attacking_allies' : 'defending_allies'] ??
      []),
  ]
  const units = new Map<string, SimulationInputs['attacker']['units'][number]>()
  for (const f of forces)
    for (const u of f.units) {
      const key = `${u.item.kind}:${u.item.id}`
      units.set(key, { ...u, count: (units.get(key)?.count ?? 0) + u.count })
    }
  const result = [...units.values()]
  if (fields) {
    const order = fields
      .filter((f) => f.side === side && f.item)
      .map((f) => `${f.item!.kind}:${f.item!.id}`)
    result.sort(
      (a, b) =>
        order.indexOf(`${a.item.kind}:${a.item.id}`) -
        order.indexOf(`${b.item.kind}:${b.item.id}`),
    )
  }
  return result
}
