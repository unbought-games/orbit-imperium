import { HttpError, request } from '../../adapters/http'
import { universeApi } from '../../adapters/api-path'
import { commandId } from '../../adapters/command-id'
import { sameBinding, type Binding } from '../../client-model/commands'
import type { Coordinator } from '../../client-model/coordinator'
import { decodeResponse } from '../../client-model/schema'
import type { components } from '../../contracts'

type S = components['schemas']
export type Briefing = S['S001SalvageBriefing']
export type Action = S['S001SalvageAction']

export async function briefing(binding: Binding, csrf: string, action: Action) {
  return decodeResponse<Briefing>(
    'S001SalvageBriefing',
    await request(
      `${universeApi(binding.universe)}/opening/salvage`,
      'POST',
      { context: { binding, request_id: commandId(crypto) }, action },
      csrf,
    ),
  )
}

// The installation can disappear between the opening check and a read.
// Never treat a failed mutation or a temporary outage as a closed expedition.
export async function readBriefing(binding: Binding, csrf: string) {
  try {
    return await briefing(binding, csrf, { type: 'Briefing' })
  } catch (error) {
    if (error instanceof HttpError && error.status === 404) return null
    throw error
  }
}

export async function sendSurvey(
  model: Coordinator,
  binding: Binding,
  origin: string,
  angle: number,
) {
  const clickedAt = model.dispatchClickTime()
  const coordinates = { galaxy: 1, system: 101, position: angle }
  const intent: S['FleetIntent4'] = {
    origin,
    mission: 'Espionage',
    destination: { type: 'EmptyPosition', coordinates, slot_revision: '0' },
    ships: [{ owner: binding.player, ship_type: 'EspionageProbe', count: '1' }],
    cargo: { metal: '0', crystal: '0', deuterium: '0' },
    speed_percent: 100,
  }
  const terms = await model.world({ type: 'FleetQuote', intent })
  const current = model.store.getState().binding
  if (
    !current ||
    !sameBinding(binding, current) ||
    !terms ||
    !('terms_hash' in terms) ||
    !('intent' in terms)
  )
    throw Error('SurveyQuoteUnavailable')
  const id = await model.send(
    {
      type: 'World',
      action: {
        type: 'LaunchFleet',
        intent,
        expected_terms_hash: terms.terms_hash,
      },
    },
    terms,
    { clickedAt, coordinates },
  )
  if (!id) throw Error('SurveyDepartureUnconfirmed')
  return id
}

export const artifactNames = {
  tile: 'Ceramic star tile',
  bearing: 'Navigation bearing',
  reel: 'Copper reel',
} as const
