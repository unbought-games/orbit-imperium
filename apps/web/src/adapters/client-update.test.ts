import { afterEach, expect, it, vi } from 'vitest'
import { request } from './http'
import { createGameUpdatesPort } from './updates'
import { clientUpdate } from './client-update'
import { readyFixture } from '../test-support/bootstrap'
import { bootstrapFixture, memoryStorage } from '../test-support/bootstrap'
import { browserDependencies, prepareRuntime } from './runtime'
import { RuntimeController } from './runtime-controller'

afterEach(() => {
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

it('delivers the successful payload across a client build change', async () => {
  const observe = vi.spyOn(clientUpdate, 'observe').mockReturnValue(true)
  vi.stubGlobal(
    'fetch',
    vi.fn(async () =>
      Response.json(
        { revision: '5' },
        {
          headers: { 'X-Orbit-Client-Build': 'new-build' },
        },
      ),
    ),
  )
  await expect(request('/v1/test')).resolves.toEqual({ revision: '5' })
  expect(observe).toHaveBeenCalledWith('new-build')
})

it('does not reload into a failed deployment and retains the original HTTP failure', async () => {
  const observe = vi.spyOn(clientUpdate, 'observe')
  vi.stubGlobal(
    'fetch',
    vi.fn(async () =>
      Response.json(
        { code: 'Unavailable' },
        { status: 503, headers: { 'X-Orbit-Client-Build': 'new-build' } },
      ),
    ),
  )
  await expect(request('/api/test')).rejects.toMatchObject({
    status: 503,
    code: 'Unavailable',
  })
  expect(observe).not.toHaveBeenCalled()
})

it('preserves successful bodyless session changes while announcing a new build', async () => {
  const observe = vi.spyOn(clientUpdate, 'observe').mockReturnValue(true)
  vi.stubGlobal(
    'fetch',
    vi.fn(
      async () =>
        new Response(null, {
          status: 204,
          headers: { 'X-Orbit-Client-Build': 'new-build' },
        }),
    ),
  )
  const deps = browserDependencies()
  Object.defineProperty(deps, 'storage', { value: memoryStorage() })
  const initial = await prepareRuntime(bootstrapFixture(), 'document', deps)
  const owner = new RuntimeController(initial, deps)
  await expect(owner.logout()).resolves.toBe(true)
  expect(owner.store.getState()).toMatchObject({
    runtime: { status: 'anonymous' },
    message: '',
    busy: false,
  })
  if (initial.status !== 'authenticated' || initial.game.status !== 'ready')
    throw Error('fixture')
  expect(initial.game.model.ready).toBe(false)
  expect(observe).toHaveBeenCalledWith('new-build')
})

it('opens delivery across a client build change', async () => {
  const observe = vi.spyOn(clientUpdate, 'observe').mockReturnValue(true)
  const binding = readyFixture(4).snapshot.candidate.binding
  const update = {
    binding,
    cursor: '1',
    event: { type: 'Invalidate', minimum_viewer_revision: '1' },
  }
  const frame =
    'event: game-update\nid: 1\ndata: ' + JSON.stringify(update) + '\n\n'
  vi.stubGlobal(
    'fetch',
    vi.fn(
      async () =>
        new Response(frame, {
          headers: {
            'Content-Type': 'text/event-stream',
            'X-Orbit-Client-Build': 'new-build',
          },
        }),
    ),
  )
  const onConnect = vi.fn(),
    onUpdate = vi.fn(),
    onDisconnect = vi.fn()
  await expect(
    createGameUpdatesPort().subscribe(binding, null, {
      signal: new AbortController().signal,
      onConnect,
      onUpdate,
      onDisconnect,
    }),
  ).resolves.toBeUndefined()
  expect(onConnect).toHaveBeenCalledOnce()
  expect(onUpdate).toHaveBeenCalledWith(update)
  expect(onDisconnect).toHaveBeenCalledOnce()
  expect(observe).toHaveBeenCalledWith('new-build')
})
