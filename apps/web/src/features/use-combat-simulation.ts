import { commandId } from '../adapters/command-id'
import { nextAllySlot, type SimulationAlly } from './simulation-allies'
import { replaceDefenderEdits } from './simulation-import'
import { useEffect, useRef, useState } from 'react'
import type { Coordinator } from '../client-model/coordinator'
import type {
  SimulationInputs,
  SimulationResponse,
} from './combat-simulation-model'
type RunState =
  | { scope: string; status: 'running' }
  | { scope: string; status: 'done'; response: SimulationResponse }
  | { scope: string; status: 'error'; diagnostic: string }
export function useCombatSimulation(
  model: Coordinator,
  scope: string,
  initialAllies: SimulationAlly[] = [],
) {
  const [allies, setAllies] = useState<SimulationAlly[]>(initialAllies)
  const [edits, setEdits] = useState<Record<string, string>>({})
  const [defenderSource, setDefenderSource] = useState<string | null>(null)
  const [state, setState] = useState<RunState | null>(null)
  const sequence = useRef(0)
  useEffect(
    () => () => {
      sequence.current++
    },
    [scope],
  )
  function edit(values: Record<string, string>) {
    sequence.current++
    setEdits((previous) => ({ ...previous, ...values }))
    setState(null)
  }
  async function run(inputs: SimulationInputs) {
    const token = ++sequence.current
    setState({ scope, status: 'running' })
    try {
      const response = await model.simulate(inputs)
      if (sequence.current === token)
        setState({ scope, status: 'done', response })
    } catch (e) {
      if (sequence.current === token)
        setState({
          scope,
          status: 'error',
          diagnostic: [
            'COMBAT-SIMULATION-RUN',
            'Run combat simulation',
            'No valid simulation result returned for the current universe.',
            e &&
            typeof e === 'object' &&
            'status' in e &&
            typeof e.status === 'number'
              ? 'HTTP ' + e.status
              : e instanceof Error
                ? e.name
                : 'Request failed',
            'Build: ' + (import.meta.env.ORBIT_CLIENT_BUILD || 'development'),
          ].join('\n'),
        })
    }
  }
  const current = state?.scope === scope ? state : null
  return {
    defenderSource,
    replaceDefender: (
      values: Record<string, string>,
      source: string | null,
    ) => {
      sequence.current++
      setState(null)
      setEdits((previous) => replaceDefenderEdits(previous, values))
      setDefenderSource(source)
    },
    allies,
    addAlly: (side: 'attacker' | 'defender') => {
      edit({})
      setAllies((previous) =>
        previous.filter((a) => a.side === side).length >=
        (side === 'attacker' ? 15 : 16)
          ? previous
          : [
              ...previous,
              {
                id: commandId(crypto),
                side,
                slot: nextAllySlot(previous, side),
              },
            ],
      )
    },
    removeAlly: (id: string) => {
      edit({})
      setAllies((previous) => previous.filter((a) => a.id !== id))
    },
    edits,
    result: current?.status === 'done' ? current.response : null,
    error: current?.status === 'error' ? current.diagnostic : null,
    running: current?.status === 'running',
    edit,
    run,
  }
}
