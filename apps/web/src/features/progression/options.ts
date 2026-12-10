import type { components } from '../../contracts'
import {
  canonical,
  type BoundProgressionOptions,
  type Command,
} from '../../client-model/commands'
import { resourceShortfalls } from '../../client-model/resources'
import type { ProgressionProps } from './shared'

export type ProgressionRequest = BoundProgressionOptions['request']

// Older servers inspect the running level itself when an inspector is opened.
export function buildingInspectorAction(
  view: ProgressionProps['view'],
  body: ProgressionProps['body'],
  id: string,
  choice: 'Upgrade' | 'Demolition',
) {
  if (view.progression.limits.development_queue_depth != null) return choice
  const active = view.constructions.find(
    (order) => order.body === body.id && order.building === id,
  )
  if (!active) return choice
  return active.target_level < (body.levels[active.building] ?? 0)
    ? 'Demolition'
    : 'Upgrade'
}

// An unpaid order targets the level reached by the time earlier orders finish.
function quotedSourceLevel(
  view: ProgressionProps['view'],
  request: ProgressionRequest | null,
) {
  if (request?.type === 'Upgrade') {
    const current = view.bodies.find((b) => b.id === request.body)?.levels[
      request.building
    ]
    const work = view.constructions.find((c) => c.body === request.body)
    if (!work || !view.progression.limits.development_queue_depth)
      return current
    const planned = work.waiting
      ?.slice()
      .reverse()
      .find((entry) => entry.building === request.building)
    return (
      planned?.target_level ??
      (work.building === request.building ? work.target_level : current)
    )
  }
  if (request?.type === 'Research') {
    const current =
      view.research.find((r) => r.research === request.research)?.level ?? 0
    const work = view.progression.research_operation
    if (!work || !view.progression.limits.development_queue_depth)
      return current
    const planned = work.waiting
      ?.slice()
      .reverse()
      .find((entry) => entry.research === request.research)
    return (
      planned?.target_level ??
      (work.research === request.research ? work.target_level : current)
    )
  }
  return null
}

export function catalogCostContext(
  view: ProgressionProps['view'],
  request: ProgressionRequest | null,
) {
  return canonical({
    protocol: view.protocol,
    binding: view.binding,
    profile: view.profile_hash,
    request,
    level: quotedSourceLevel(view, request),
  })
}

export function currentCatalogCost(
  proposal: BoundProgressionOptions | null,
  view: ProgressionProps['view'],
) {
  const terms = proposal?.terms
  if (
    !proposal ||
    proposal.protocol !== view.protocol ||
    canonical(proposal.binding) !== canonical(view.binding) ||
    !terms ||
    terms.type === 'Transport' ||
    terms.profile_hash !== view.profile_hash
  )
    return null
  switch (terms.type) {
    case 'Building': {
      const body = view.bodies.find((body) => body.id === terms.body)
      if (
        terms.action !== 'Upgrade' ||
        !body ||
        quotedSourceLevel(view, proposal.request) !== terms.source_level
      )
        return null
      return terms.paid
    }
    case 'Research': {
      const level = quotedSourceLevel(view, proposal.request)
      if (
        !view.bodies.some((body) => body.id === terms.host) ||
        level !== terms.source_level
      )
        return null
      return terms.paid
    }
    case 'Manufacture':
      return view.bodies.some((body) => body.id === terms.body)
        ? terms.unit_cost
        : null
  }
}

// Balances and sample timestamps change during normal polling. They do not
// change quoted terms; eligibility is derived directly from the current view.
// Structural changes invalidate server terms and non-resource blockers.
export function progressionContext(view: ProgressionProps['view']) {
  return canonical({
    protocol: view.protocol,
    binding: view.binding,
    profile: view.profile_hash,
    speed: view.speed,
    vacation: view.protocol === 4 && !!view.vacation?.active,
    // Explicit quote inputs exclude names, artwork/colony metadata and sampled
    // balances. Keep climate and energy inputs for server benefit projections.
    bodies: view.bodies.map((body) => ({
      id: body.id,
      kind: body.kind,
      coordinates: body.coordinates,
      levels: body.levels,
      fields: body.fields,
      fields_used: body.fields_used,
      fields_reserved: body.fields_reserved,
      energy: body.energy,
      inventories: body.inventories,
      silo: body.silo,
      min_temperature: body.min_temperature,
      max_temperature: body.max_temperature,
    })),
    research: view.research,
    catalog: view.catalog,
    capabilities: view.capabilities,
    constructions: view.constructions,
    researchOperation: view.progression.research_operation,
    manufacturing: view.progression.manufacturing,
    limits: view.progression.limits,
  })
}

export function currentProgressionOptions<
  T extends Pick<
    BoundProgressionOptions,
    'request' | 'terms' | 'blockers' | 'queue_position'
  >,
>(proposal: T, view: ProgressionProps['view']): T | null {
  const request = proposal.request
  const id = request.type === 'Research' ? request.host : request.body
  const body = view.bodies.find((body) => body.id === id)
  if (!body) return null
  const terms = proposal.terms
  if (!terms || !('paid' in terms) || proposal.queue_position) return proposal
  const resources = {
    metal: 'Metal',
    crystal: 'Crystal',
    deuterium: 'Deuterium',
  } as const
  return {
    ...proposal,
    blockers: [
      ...proposal.blockers.filter(
        (blocker) => blocker.code !== 'InsufficientResources',
      ),
      ...resourceShortfalls(terms.paid, body.amounts).map(
        ({ name, required, actual }) => ({
          code: 'InsufficientResources' as const,
          requirement: null,
          required,
          actual,
          resource: resources[name],
          unit: 'MicroResource' as const,
        }),
      ),
    ],
  }
}

export function progressionCommand(
  proposal: BoundProgressionOptions | null,
): Command | null {
  if (!proposal?.terms_hash) return null
  const request = proposal.request
  const expected_terms_hash = proposal.terms_hash
  switch (request.type) {
    case 'Upgrade':
      return { ...request, type: 'StartUpgrade', expected_terms_hash }
    case 'Demolition':
      return { ...request, type: 'StartDemolition', expected_terms_hash }
    case 'Research':
      return { ...request, type: 'StartResearch', expected_terms_hash }
    case 'Manufacture':
      return { ...request, type: 'StartManufacture', expected_terms_hash }
  }
}

export function technologyRequest(
  key: components['schemas']['CatalogEntry3']['key'],
  body: string,
  action: 'Upgrade' | 'Demolition',
  quantity: string,
): ProgressionRequest | null {
  switch (key.kind) {
    case 'Building':
      return { type: action, body, building: key.id }
    case 'Research':
      return { type: 'Research', host: body, research: key.id }
    case 'Ship':
    case 'Defense':
    case 'Missile':
      if (
        !/^[1-9][0-9]*$/.test(quantity) ||
        quantity.length > 19 ||
        BigInt(quantity) > 9223372036854775807n
      )
        return null
      return { type: 'Manufacture', body, item: key, quantity }
    default:
      return null
  }
}
