import type { Action, Briefing } from '../salvage/actions'

export type Reserve = NonNullable<Briefing['referendum']>
type Decision = Extract<Action, { type: 'Referendum' }>
export type Choice = Decision['choice']

export function choiceLabel(v: Reserve, choice: Choice) {
  switch (choice) {
    case 'council':
      return 'Council'
    case 'independent':
      return 'Independent'
    case 'freight':
      return `${v.cargos} Large Cargos`
    case 'escorts':
      return `${v.cruisers} Cruisers`
  }
}

export function decision(
  phase: Reserve['phase'],
  choice?: Choice,
): Decision | undefined {
  if (!choice || phase === 'release') return
  if (choice === 'council' || choice === 'independent')
    return phase === 'mandate'
      ? { type: 'Referendum', round: phase, choice }
      : undefined
  return phase === 'mandate'
    ? undefined
    : { type: 'Referendum', round: phase, choice }
}

export function deadline(ms: number) {
  const date = new Date(ms)
  return (
    date.toLocaleString('en-US', {
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
      hourCycle: 'h23',
      timeZone: 'UTC',
    }) + ' UTC'
  )
}

export function councilChoice(v: Reserve) {
  return v.escorts > v.freight ? 'escorts' : 'freight'
}

export function issued(v: Reserve) {
  if (v.phase === 'claim') return v.mine?.claim
  if (v.phase === 'release') return councilChoice(v)
}

export function scene(v: Reserve) {
  const vote = v.phase === 'mandate' || v.phase === 'resolution'
  const recorded = v.phase === 'release' ? null : v.mine?.[v.phase]
  const canDecide = !!v.mine && !recorded && v.phase !== 'release' && !v.stopped
  const title = {
    mandate: 'Who speaks for Andromeda?',
    resolution: 'Which ships should everyone get?',
    claim: canDecide ? 'Choose your ships' : 'Each captain decides',
    release:
      councilChoice(v) === 'escorts'
        ? 'The shipyard sends Cruisers'
        : 'The shipyard sends Large Cargos',
  }[v.phase]
  return {
    title,
    recorded,
    vote,
    canDecide,
    priority: canDecide ? (v.urgent ? 90 : 50) : 20,
  }
}
