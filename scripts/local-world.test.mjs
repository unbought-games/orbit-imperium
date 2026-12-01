import test from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { resolveLocalWorld, freePort } from './local-world.mjs'
import { pressServerEnv, pressBrowserDevEnv } from './local-press.mjs'

test('the local newspaper file configures only the backend and respects explicitly disabling it', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'orbit-press-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const file = join(dir, 'press.env')
  assert.deepEqual(pressServerEnv({}, file), {})
  writeFileSync(
    file,
    [
      'ORBIT_PRESS_OPENAI_API_KEY=local-test-key',
      'ORBIT_PRESS_EDITOR_MODEL=local-editor',
      'DATABASE_URL=should-not-override-the-playground',
    ].join('\n'),
  )
  const backend = pressServerEnv({ DATABASE_URL: 'playground' }, file)
  assert.equal(backend.ORBIT_PRESS_OPENAI_API_KEY, 'local-test-key')
  assert.equal(backend.DATABASE_URL, 'playground')
  assert.equal(
    pressBrowserDevEnv(backend).ORBIT_PRESS_OPENAI_API_KEY,
    undefined,
  )
  assert.equal(
    pressServerEnv({ ORBIT_PRESS_OPENAI_API_KEY: '' }, file)
      .ORBIT_PRESS_OPENAI_API_KEY,
    '',
  )
})
test('worktree database identity is stable, isolated, and not inherited from ambient Compose', (t) => {
  const a = mkdtempSync(join(tmpdir(), 'orbit-world-a-')),
    b = mkdtempSync(join(tmpdir(), 'orbit-world-b-'))
  t.after(() => {
    rmSync(a, { recursive: true })
    rmSync(b, { recursive: true })
  })
  assert.equal(resolveLocalWorld(a).project, resolveLocalWorld(a).project)
  assert.notEqual(resolveLocalWorld(a).project, resolveLocalWorld(b).project)
  assert.match(
    resolveLocalWorld(a, { COMPOSE_PROJECT_NAME: 'production' }).project,
    /^orbit-dev-/,
  )
  assert.equal(resolveLocalWorld(a).env.ORBIT_DB_PUBLISHED_PORT, '0')
})
test('ports are assigned by the operating system', async () => {
  assert.ok((await freePort()) > 0)
})
