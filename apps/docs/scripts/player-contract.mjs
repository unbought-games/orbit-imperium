import { operations, slugFor } from './operations.mjs'

const feeds = new Set([
  '/v1/public/universes/{universe}/players',
  '/v1/public/universes/{universe}/planets',
])

// The gameplay decoder chooses a permission group at these discriminators.
const unionByGroup = {
  alliance_media: 'AllianceMediaAction',
  alliance_query: 'AllianceQuery',
  arrival: 'ArrivalAction',
  chat_query: 'ChatQuery',
  press_query: 'PressQuery',
  profile_source: 'ProfileSource',
  progression_options: 'ProgressionQuoteRequest',
  quote: 'QuoteRequest3',
  report_share: 'ReportShareAction',
  social_query: 'SocialQuery',
  world_query: 'WorldQuery4',
}

function resolveRef(document, reference) {
  if (!reference.startsWith('#/components/'))
    throw new Error('Unexpected reference ' + reference)
  const [, , section, key] = reference.split('/')
  const value = document.components[section]?.[key]
  if (value === undefined)
    throw new Error('Missing OpenAPI component ' + reference)
  return value
}

export function resolve(document, schema) {
  return schema?.$ref ? resolveRef(document, schema.$ref) : schema
}

function readPermissions(catalog, access) {
  const required = access.requires ?? access.public_or_player
  return required?.every((id) => catalog.effects[id] === 'read')
    ? required
    : undefined
}

function projectAccess(document, access) {
  const catalog = document['x-player-permission-catalog']
  if (access === 'public') return {}
  const required = readPermissions(catalog, access)
  if (required) return { required }
  const group = access.cases ?? access.each
  const entries = Object.entries(catalog.groups[group] ?? {})
  if (!entries.length)
    throw new Error(
      'Unclassified player key operation ' + JSON.stringify(access),
    )
  const allowed = Object.fromEntries(
    entries.flatMap(([key, rule]) => {
      const ids = readPermissions(catalog, rule)
      return ids ? [[key, ids]] : []
    }),
  )
  if (group === 'preferences') {
    if (Object.keys(allowed).join() !== 'preferences absent or null')
      throw new Error('Review player preference read contract')
    document.components.schemas.PlayerPreferencesRequest.properties.preferences =
      { type: 'null' }
    return { cases: allowed }
  }
  const schema = document.components.schemas[unionByGroup[group]]
  if (!schema?.oneOf)
    throw new Error('Missing request discriminator for ' + group)
  schema.oneOf = schema.oneOf.filter((choice) => {
    const key = resolve(document, choice).properties?.type?.const
    if (!Object.hasOwn(catalog.groups[group], key))
      throw new Error('Unclassified request variant ' + group + '/' + key)
    return Object.hasOwn(allowed, key)
  })
  if (!schema.oneOf.length)
    throw new Error('No readable request variants in ' + group)
  // Some permissions span legacy protocol variants absent from today's wire schema.
  return {
    cases: Object.fromEntries(
      schema.oneOf.map((choice) => {
        const key = resolve(document, choice).properties.type.const
        return [key, allowed[key]]
      }),
    ),
  }
}

function copyReachableComponents(document, paths) {
  const components = {
    schemas: {},
    securitySchemes: {
      PlayerApiKey: document.components.securitySchemes.PlayerApiKey,
    },
  }
  function visit(value) {
    if (!value || typeof value !== 'object') return
    if (value.$ref) {
      const [, , section, key] = value.$ref.split('/')
      const group = (components[section] ??= {})
      if (!Object.hasOwn(group, key)) {
        group[key] = resolveRef(document, value.$ref)
        visit(group[key])
      }
    }
    Object.values(value).forEach(visit)
  }
  visit(paths)
  return components
}

export function playerContract(input) {
  const document = structuredClone(input)
  const paths = {}
  const pageOwners = new Map()
  for (const [path, item] of Object.entries(document.paths)) {
    for (const [method, operation] of Object.entries(item)) {
      const publicFeed = method === 'get' && feeds.has(path)
      if (
        !publicFeed &&
        !operation.security?.some((scheme) =>
          Object.hasOwn(scheme, 'PlayerApiKey'),
        )
      )
        continue
      const access = operation['x-player-access']
      const scope = projectAccess(document, access)
      const slug = slugFor(path)
      const page = (publicFeed ? 'public/' : 'player/') + slug
      const owner = method.toUpperCase() + ' ' + path
      if (pageOwners.has(page))
        throw new Error(
          'Duplicate reference page ' +
            page +
            ' for ' +
            pageOwners.get(page) +
            ' and ' +
            owner,
        )
      pageOwners.set(page, owner)
      const [title, summary] = operations[slug] ?? [
        operation.summary,
        operation.description,
      ]
      if (!title || !summary)
        throw new Error(
          'Give the player operation a title and description: ' + path,
        )

      const parameters = [
        ...(item.parameters ?? []),
        ...(operation.parameters ?? []),
      ].filter(
        (entry) =>
          resolve(document, entry).name.toLowerCase() !== 'x-csrf-token',
      )
      const tag = publicFeed ? 'Public universe data' : 'Player API'
      const entry = {
        operationId: operation.operationId ?? slug.replaceAll('-', '_'),
        summary: title,
        description: summary,
        tags: [tag],
        security: publicFeed
          ? []
          : access.public_or_player
            ? [{}, { PlayerApiKey: [] }]
            : [{ PlayerApiKey: [] }],
        parameters,
        responses: operation.responses,
      }
      if (operation.requestBody) entry.requestBody = operation.requestBody
      if (!publicFeed) entry['x-read-permissions'] = scope
      ;(paths[path] ??= {})[method] = entry
    }
  }
  return {
    openapi: document.openapi,
    info: { ...document.info, title: 'Orbit Imperium player and public API' },
    paths,
    components: copyReachableComponents(document, paths),
  }
}
