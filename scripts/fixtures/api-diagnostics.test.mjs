import assert from 'node:assert/strict'
import { test } from 'node:test'
import { checkFixtureStartupMethod, isOrbitApiUrl, isStartupRead, unexpectedFixtureApi } from '../../apps/web/tests/fixtures/api-diagnostics.ts'

function reject(payload, path, operation) {
  const request = {
    method: () => 'POST',
    url: () => 'https://fixture.test/v1/' + path + '?epoch=private',
    postDataJSON: () => JSON.parse(payload),
  }
  assert.throws(() => unexpectedFixtureApi({ request: () => request }), {
    message: 'Unexpected fixture API operation: POST /v1/' + path + operation,
  })
}

test('the unexpected call identifies the bound operation without dumping payload or query data', () => {
  for (const [payload, operation] of [
    [{ type: 'System' }, 'System'],
    [{ query: { type: 'Conversations' } }, 'Conversations'],
    [{ action: { type: 'Equip' } }, 'Equip'],
    [{ source: { type: 'Galaxy' } }, 'Galaxy'],
    [{ request: { type: 'Repair' } }, 'Repair'],
    [
      {
        requests: [{ type: 'Repair' }, { type: 'Upgrade' }, { type: 'Repair' }],
      },
      'Repair, Upgrade',
    ],
    [{ command: { type: 'StartUpgrade' } }, 'StartUpgrade'],
    [
      {
        gameplay: {
          command: { type: 'World', action: { type: 'LaunchFleet' } },
        },
      },
      'LaunchFleet',
    ],
  ]) {
    reject(
      JSON.stringify({ ...payload, password: 'private' }),
      'world',
      ' (' + operation + ')',
    )
  }
  reject('null', 'world', '')
  reject('incomplete', 'world', ' (invalid JSON)')
})

test('fixture routing distinguishes the API root, obsolete requests and versioned artwork', () => {
  const origin = 'https://fixture.test'
  for (const [path, canonical, retired] of [
    ['/v1/session', true, false],
    ['/api/v1/session', false, true],
    ['/api/v4/universes/u/world', false, true],
    ['/art/ship-skins/orbit-base-light-fighter/v1/manifest.json', false, false],
  ]) {
    const url = new URL(path, origin)
    assert.equal(isOrbitApiUrl(url), canonical)
    const observe = () => checkFixtureStartupMethod({url: () => url.href, method: () => 'GET'}, origin)
    if (retired) assert.throws(observe, /Retired fixture API route/)
    else observe()
  }
})

test('server-backed embedded startup detects reads from either deployed URL family', () => {
  for (const prefix of ['/v1', '/api/v1', '/api/v3']) {
    for (const suffix of ['session', 'registration', 'bootstrap', 'universes/u/binding?request_id=id', 'universes/u/settings'])
      assert.equal(isStartupRead(new URL(prefix + '/' + suffix, 'https://fixture.test')), true)
  }
  for (const path of ['/u/andromeda/b/m/settings', '/v1/session/renew', '/art/v1/settings'])
    assert.equal(isStartupRead(new URL(path, 'https://fixture.test')), false)
})
