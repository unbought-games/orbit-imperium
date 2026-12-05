import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { requestExample } from './examples.mjs'
import { mkdtempSync, readFileSync, rmSync, existsSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { playerContract, resolve } from './player-contract.mjs'
import { generateReference } from './reference.mjs'

const source = JSON.parse(
  readFileSync(
    new URL('../../../contracts/openapi.json', import.meta.url),
    'utf8',
  ),
)
const reference = playerContract(source)
const base = '/v1/universes/{universe}/'

test('player reference includes read-only POSTs and anonymous feeds with their real credential requirements', () => {
  assert.deepEqual(reference.paths[base + 'reports'].post.security, [
    { PlayerApiKey: [] },
  ])
  assert.deepEqual(
    reference.paths['/v1/public/universes/{universe}/players'].get.security,
    [],
  )
  assert.deepEqual(
    reference.paths['/v1/public/universes/{universe}/planets'].get.security,
    [],
  )
  assert.deepEqual(Object.keys(reference.paths[base + 'api-keys']), ['get'])
  for (const path of ['commands', 'machine/commands', 'reports/read'])
    assert.equal(reference.paths[base + path], undefined)
  assert.equal(
    reference.paths['/v1/rewards/service/alliance-snapshot'],
    undefined,
  )
  const detail = reference.paths[base + 'reports/{report}'].post
  assert.ok(
    detail.parameters.some(
      (p) => p.name === 'report' && p.in === 'path' && p.required,
    ),
  )
})

test('mixed endpoints expose only grantable request shapes in both metadata and the downloaded schema', () => {
  const schemas = reference.components.schemas
  assert.deepEqual(
    schemas.ReportShareAction.oneOf.map((v) => v.properties.type.const),
    ['Status'],
  )
  assert.deepEqual(
    schemas.ArrivalAction.oneOf.map((v) => v.properties.type.const),
    ['Load'],
  )
  assert.deepEqual(
    schemas.AllianceMediaAction.oneOf.map((v) => v.properties.type.const),
    ['List'],
  )
  assert.deepEqual(schemas.PlayerPreferencesRequest.properties.preferences, {
    type: 'null',
  })
  assert.ok(
    schemas.WorldQuery4.oneOf.some(
      (v) => v.properties.type.const === 'JumpQuote',
    ),
  )
  const share = reference.paths[base + 'reports/{report}/share'].post
  assert.deepEqual(share['x-read-permissions'].cases, {
    Status: ['reports.share_status'],
  })
  assert.ok(
    share.parameters.every(
      (p) => resolve(reference, p).name !== 'X-CSRF-Token',
    ),
  )
  assert.deepEqual(
    source.components.schemas.ReportShareAction.oneOf.map(
      (v) => v.properties.type.const,
    ),
    ['Status', 'Create', 'Revoke'],
  )
  assert.equal(schemas.CommandEnvelopeV4, undefined)
})

test('regeneration follows the source permission catalog and leaves the canonical source intact', () => {
  const changes = structuredClone(source)
  changes['x-player-permission-catalog'].effects['alliance_media.list'] =
    'write'
  assert.throws(() => playerContract(changes), /No readable request variants/)
  assert.equal(
    source['x-player-permission-catalog'].effects['alliance_media.list'],
    'read',
  )
})

test('report and bulk pages contain readable field definitions, executable examples and guide links', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'orbit-docs-reference-'))
  t.after(() => rmSync(root, { recursive: true, force: true }))
  generateReference(source, root)
  const page = (name) =>
    readFileSync(join(root, 'content/reference', name + '.mdx'), 'utf8')
  const reports = page('player/reports')
  for (const token of [
    'Espionage',
    'next_cursor',
    'jq -n',
    '## Request body',
    '/docs/guides/reports',
  ])
    assert.ok(reports.includes(token), token)
  assert.match(page('player/report-share'), /\| `Status`/)
  assert.doesNotMatch(page('player/report-share'), /\b(Create|Revoke)\b/)
  assert.match(page('player/world'), /\| `JumpQuote`/)
  assert.match(page('public/players'), /If-None-Match/)
  assert.match(page('public/planets'), /00:00 UTC/)
  assert.equal(
    existsSync(join(root, 'content/reference/player/commands.mdx')),
    false,
  )
  assert.deepEqual(
    JSON.parse(readFileSync(join(root, 'public/openapi.json'))),
    reference,
  )
})

test('overlapping readable operations cannot overwrite the same reference page', () => {
  const changes = structuredClone(source)
  const path = base + 'reports'
  changes.paths[path].get = structuredClone(changes.paths[path].post)
  assert.throws(
    () => playerContract(changes),
    /Duplicate reference page player\/reports for POST .* and GET /,
  )
})

test('global GET and POST examples resolve the host and universe in Bash', () => {
  const route = '/v1/history/{universe}/{id}'
  for (const method of ['get', 'post']) {
    const [, example] = requestExample(method, route, 'history', false)
    const script = [
      'set -eu',
      'ORBIT_UNIVERSE_API=https://game.example/v1/universes/local',
      'ORBIT_API_KEY=example EVENT_ID=event',
      'orbit_context() { echo "{}"; }',
      'curl() { printf "%s\\n" "${!#}"; }',
      example,
    ].join('\n')
    assert.equal(
      execFileSync('bash', ['-c', script], { encoding: 'utf8' }).trim(),
      'https://game.example/v1/history/local/event',
    )
  }
})
