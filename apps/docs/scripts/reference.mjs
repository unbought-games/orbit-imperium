import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { excerpts, requestExample } from './examples.mjs'
import { guideFor, operations, reportFilters, slugFor } from './operations.mjs'
import { playerContract, resolve } from './player-contract.mjs'

const docs = fileURLToPath(new URL('../', import.meta.url))
const contractPath = new URL('../../../contracts/openapi.json', import.meta.url)
const link = (label, slug) => '[' + label + '](/docs/' + slug + ')'
const code = (value) => '`' + value + '`'
const block = (language, value) => '```' + language + '\n' + value + '\n```'
const json = (value) => JSON.stringify(value, null, 2) + '\n'

function frontmatter(title, description) {
  return (
    '---\ntitle: ' +
    JSON.stringify(title) +
    '\ndescription: ' +
    JSON.stringify(description) +
    '\n---'
  )
}

function textCell(value) {
  return String(value)
    .replace(/[{}<>|]/g, (char) => '&#' + char.codePointAt(0) + ';')
    .replaceAll('\n', ' ')
}

function table(headings, rows) {
  if (!rows.length) return ''
  const columns = headings
    .map((_, i) => i)
    .filter((i) => rows.some((row) => row[i]))
  const line = (cells) => '| ' + columns.map((i) => cells[i]).join(' | ') + ' |'
  return [
    line(headings),
    line(headings.map(() => '---')),
    ...rows.map(line),
  ].join('\n')
}

function typeName(schema) {
  if (schema === false) return 'unavailable'
  if (schema.$ref) return schema.$ref.split('/').at(-1)
  if (schema.const !== undefined) return JSON.stringify(schema.const)
  if (schema.type === 'array') return typeName(schema.items ?? {}) + '[]'
  if (schema.enum) return schema.enum.map(String).join(', ')
  const alternatives = schema.oneOf ?? schema.anyOf
  if (alternatives)
    return alternatives.length <= 3
      ? alternatives.map(typeName).join(' or ')
      : 'one of ' + alternatives.length + ' shapes'
  if (schema.format) return schema.format
  return [schema.type ?? 'value'].flat().join(' or ')
}

function objectFields(document, schema) {
  const resolved = resolve(document, schema)
  const rows = Object.entries(resolved?.properties ?? {}).map(
    ([name, field]) => {
      let detail = field.description ?? ''
      if (field.minimum !== undefined && field.maximum !== undefined)
        detail ||= 'From ' + field.minimum + ' to ' + field.maximum + '.'
      return [
        code(name),
        code(typeName(field)),
        resolved.required?.includes(name) ? 'Required' : 'Optional',
        textCell(detail),
      ]
    },
  )
  return table(['Field', 'Type', 'Presence', 'Details'], rows)
}

function shapeSection(document, schema) {
  if (!schema) return ''
  const resolved = resolve(document, schema)
  if (resolved?.type === 'array')
    return (
      'An array of ' +
      code(typeName(resolved.items)) +
      ' records.\n\n' +
      objectFields(document, resolved.items)
    )
  if (resolved?.properties) return objectFields(document, schema)
  const options = resolved?.oneOf ?? resolved?.anyOf ?? []
  const latest = options.findLast((option) => /4$/.test(option.$ref ?? ''))
  if (latest)
    return (
      'The universe selects the protocol version. Fields for protocol 4 are shown below.\n\n' +
      shapeSection(document, latest)
    )
  if (options.length) {
    return (
      'Available shapes: ' +
      options
        .map((option) =>
          code(
            option.properties?.type?.const ??
              option.properties?.status?.const ??
              typeName(option),
          ),
        )
        .join(', ') +
      '.'
    )
  }
  return ''
}

function requestVariants(document, body) {
  const root = resolve(document, body)
  const parts = [['', root], ...Object.entries(root?.properties ?? {})]
  for (const [field, property] of parts) {
    const choices = resolve(document, property.items ?? property)?.oneOf
    if (
      !choices?.length ||
      !choices.every((choice) => choice.properties?.type?.const)
    )
      continue
    const fields = choices.map((choice) => {
      const names = Object.entries(choice.properties).filter(
        ([name]) => !['type', 'context'].includes(name),
      )
      const inputs = names.map(
        ([name, spec]) =>
          code(name) +
          ' (' +
          code(typeName(spec)) +
          (choice.required.includes(name) ? '' : ', optional') +
          ')',
      )
      return [code(choice.properties.type.const), inputs.join(', ') || 'None']
    })
    const discriminator =
      (field ? field + (property.items ? '[].' : '.') : '') + 'type'
    return (
      '### Request variants\n\n' +
      table([code(discriminator), 'Additional fields'], fields)
    )
  }
  return ''
}

function parameterSection(document, parameters) {
  const rows = parameters.map((entry) => {
    const p = resolve(document, entry)
    return [
      code(p.name),
      p.in,
      code(typeName(p.schema)),
      p.required ? 'Required' : 'Optional',
      textCell(p.description ?? ''),
    ]
  })
  return rows.length
    ? '## Parameters\n\n' +
        table(['Name', 'Location', 'Type', 'Presence', 'Details'], rows)
    : ''
}

function permissions(operation) {
  const scope = operation['x-read-permissions']
  if (!scope)
    return 'Public feed. Anyone can download this snapshot without credentials.'
  const auth = operation.security.some((rule) => !Object.keys(rule).length)
    ? 'Published content is available anonymously. An authorized player key can access its permitted view.'
    : 'Send a player API key in the ' +
      code('Authorization: Bearer') +
      ' header.'
  if (scope.required)
    return (
      auth +
      ' Required permissions: ' +
      scope.required.map(code).join(', ') +
      '.'
    )
  return (
    auth +
    '\n\n' +
    table(
      ['Readable request', 'Required permissions'],
      Object.entries(scope.cases).map(([variant, ids]) => [
        code(variant),
        ids.map(code).join(', '),
      ]),
    )
  )
}

const statusText = {
  200: 'The request succeeded.',
  400: 'Check the request shape, IDs and parameter values.',
  401: 'Supply a valid player key.',
  403: 'The operation or resource is unavailable to this credential.',
  404: 'Check the resource ID and its visibility.',
  409: 'Check the error code and refresh stale context.',
  410: 'The requested cursor or resource is no longer available.',
  413: 'Reduce the request size.',
  422: 'Check the requested values and operation.',
  426: 'Check the universe protocol.',
  429: 'Slow down and honor Retry-After when supplied.',
  503: 'The service is temporarily unavailable.',
}

function statusSection(operation) {
  const rows = Object.entries(operation.responses).map(([status, response]) => {
    const generic = [
      'Typed service problem',
      'Access or bot participation denied',
      'Bound response',
    ].includes(response.description)
    return [
      code(status),
      textCell(
        generic
          ? (statusText[status] ?? response.description)
          : response.description,
      ),
    ]
  })
  return (
    '## Status codes\n\n' +
    table(['Status', 'Meaning'], rows) +
    '\n\n' +
    link('Errors and recovery', 'errors')
  )
}

function operationPage(document, path, method, op, group, slug) {
  const isPublic = group === 'public'
  const [instructions, command] = requestExample(method, path, slug, isPublic)
  const [guide, guideSlug] = guideFor(slug, isPublic)
  const body = op.requestBody?.content?.['application/json']?.schema
  const success = op.responses['200'].content
  const response = success['application/json']?.schema
  const format = Object.keys(success).map(code).join(', ')
  const data = resolve(document, response)?.properties?.data
  const detail = data && objectFields(document, data)
  const sections = [
    frontmatter(op.summary, op.description),
    block('http', method.toUpperCase() + ' ' + path),
    '## Request',
    isPublic
      ? instructions
      : [
          'Use the credentials and Bash helpers from ' +
            link('Authentication', 'authentication') +
            '.',
          instructions.trim(),
        ]
          .filter(Boolean)
          .join(' '),
    block('bash', command),
    slug === 'reports' ? reportFilters : '',
    '## Access\n\n' + permissions(op),
    parameterSection(document, op.parameters),
    body ? '## Request body\n\n' + shapeSection(document, body) : '',
    body ? requestVariants(document, body) : '',
    slug === 'reports'
      ? '### Report filters\n\n' +
        objectFields(document, resolve(document, body).properties.filter)
      : '',
    '## Response\n\n' + format,
    excerpts[slug]
      ? 'Example response' +
        (isPublic ? '' : ' excerpt') +
        ':\n\n' +
        block('json', JSON.stringify(excerpts[slug], null, 2))
      : '',
    shapeSection(document, response),
    detail ? '### Response data\n\n' + detail : '',
    statusSection(op),
    '## Related\n\n' +
      link(guide, guideSlug) +
      ' · ' +
      link('Download the OpenAPI contract', 'openapi.json'),
  ]
  return sections.filter(Boolean).join('\n\n') + '\n'
}

function overview(title, description, pages, group) {
  return (
    [
      frontmatter(title, description),
      ...pages.map(
        ({ slug, title: page, description: note }) =>
          '- ' + link(page, 'reference/' + group + '/' + slug) + ' — ' + note,
      ),
    ].join('\n\n') + '\n'
  )
}

export function generateReference(input, root = docs) {
  const document = playerContract(input)
  const directory = join(root, 'content', 'reference')
  rmSync(directory, { recursive: true, force: true })
  const pages = { player: [], public: [] }
  for (const name of Object.keys(pages))
    mkdirSync(join(directory, name), { recursive: true })
  for (const [path, item] of Object.entries(document.paths)) {
    for (const [method, op] of Object.entries(item)) {
      const slug = slugFor(path)
      const group = op.security.length ? 'player' : 'public'
      writeFileSync(
        join(directory, group, slug + '.mdx'),
        operationPage(document, path, method, op, group, slug),
      )
      pages[group].push({
        slug,
        title: op.summary,
        description: op.description,
      })
    }
  }
  const order = Object.keys(operations)
  const groupNames = { player: 'Player API', public: 'Public universe data' }
  const descriptions = {
    player:
      'Read your empire with a player key. Each endpoint documents its request, permissions and response.',
    public:
      'Download complete snapshots of the public player roster and occupied planets in a universe.',
  }
  writeFileSync(
    join(directory, 'meta.json'),
    json({ title: 'API reference', pages: ['player', 'public'] }),
  )
  for (const [group, list] of Object.entries(pages)) {
    list.sort((a, b) => order.indexOf(a.slug) - order.indexOf(b.slug))
    writeFileSync(
      join(directory, group, 'meta.json'),
      json({ title: groupNames[group], pages: list.map((page) => page.slug) }),
    )
    writeFileSync(
      join(directory, group, 'index.mdx'),
      overview(groupNames[group], descriptions[group], list, group),
    )
  }
  writeFileSync(
    join(directory, 'index.mdx'),
    [
      frontmatter(
        'API reference',
        'Browse the endpoints for player tools and public universe trackers.',
      ),
      '## Player API',
      descriptions.player +
        ' Start with ' +
        link('binding discovery', 'reference/player/binding') +
        ' or ' +
        link('browse player endpoints', 'reference/player') +
        '.',
      '## Public universe data',
      descriptions.public +
        ' Browse the ' +
        link('public endpoints', 'reference/public') +
        '.',
      '## OpenAPI',
      link('Download the OpenAPI 3.1 contract', 'openapi.json') +
        ' for the endpoints in this reference.',
    ].join('\n\n') + '\n',
  )
  mkdirSync(join(root, 'public'), { recursive: true })
  writeFileSync(join(root, 'public', 'openapi.json'), json(document))
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(process.argv[1]).href
) {
  generateReference(JSON.parse(readFileSync(contractPath, 'utf8')))
}
