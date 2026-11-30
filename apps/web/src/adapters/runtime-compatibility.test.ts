import { afterEach, expect, it, vi } from 'vitest'
import { Coordinator } from '../client-model/coordinator'
import { bootstrapFixture, id } from '../test-support/bootstrap'
import { clientUpdate } from './client-update'
import {
  browserDependencies,
  loadInitialRuntime,
  runtimeNeedsRecovery,
} from './runtime'
import { RuntimeController } from './runtime-controller'

afterEach(() => {
  clientUpdate.store.setState({ status: 'current' }, true)
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

function recovery() {
  const deps = browserDependencies()
  const owner = new RuntimeController(
    { status: 'unavailable', signupEnabled: false },
    deps,
  )
  const fetch = vi.fn<typeof globalThis.fetch>()
  vi.stubGlobal('fetch', fetch)
  return { deps, owner, fetch }
}

it.each(['document', 'retry', 'login', 'signup'] as const)(
  'a readable %s bootstrap followed by a local storage failure retains ordinary recovery',
  async (source) => {
    const { deps, owner, fetch } = recovery()
    // Only local persistence fails. Exercise the real HTTP decoder and coordinator startup.
    vi.spyOn(deps.platform.pendingCommands!, 'load').mockImplementation(() => {
      throw new DOMException('Unavailable storage', 'SecurityError')
    })
    fetch
      .mockResolvedValueOnce(new Response('{'))
      .mockResolvedValueOnce(Response.json(bootstrapFixture(4)))
    await owner.retry()
    expect(clientUpdate.store.getState().status).toBe('incompatible')

    async function recover() {
      if (source === 'document') return loadInitialRuntime(deps, true)
      if (source === 'retry') await owner.retry(false, 'automatic')
      else await owner.authenticate(source === 'signup', 'player', 'password')
      return owner.store.getState().runtime
    }
    const runtime = await recover()
    expect(runtime).toMatchObject({
      status: 'authenticated',
      game: { status: 'unavailable', code: 'Unavailable' },
    })
    expect(runtimeNeedsRecovery(runtime)).toBe(true)
    expect(clientUpdate.store.getState().status).toBe('current')
  },
)

it('rejects a readable but foreign binding without activating it or attributing a format error to it', async () => {
  const { deps, owner, fetch } = recovery()
  const createPort = vi.spyOn(deps, 'createPort')
  const dto = bootstrapFixture(4)
  if (dto.result.status !== 'authenticated') throw Error('fixture')
  dto.result.session.memberships[0].player = id(98)
  fetch
    .mockResolvedValueOnce(new Response('{'))
    .mockResolvedValueOnce(Response.json(dto))
  await owner.retry()
  await owner.retry()
  const runtime = owner.store.getState().runtime
  expect(runtime).toMatchObject({
    status: 'authenticated',
    game: { status: 'unavailable', code: 'InvalidBootstrap' },
  })
  expect(runtimeNeedsRecovery(runtime)).toBe(false)
  expect(createPort).not.toHaveBeenCalled()
  expect(clientUpdate.store.getState().status).toBe('current')
})

it('an older coordinator finishing preparation cannot clear a newer malformed response', async () => {
  const { owner, fetch } = recovery()
  let enter!: () => void, release!: () => void
  const entered = new Promise<void>((resolve) => {
    enter = resolve
  })
  const released = new Promise<void>((resolve) => {
    release = resolve
  })
  const original = Coordinator.prototype.initialize
  vi.spyOn(Coordinator.prototype, 'initialize').mockImplementation(
    async function (this: Coordinator, session, snapshot) {
      await original.call(this, session, snapshot)
      enter()
      await released
    },
  )
  fetch
    .mockResolvedValueOnce(Response.json(bootstrapFixture()))
    .mockResolvedValueOnce(new Response('{'))
  const previous = owner.retry(false, 'automatic')
  await entered
  try {
    await owner.retry()
    expect(clientUpdate.store.getState().status).toBe('incompatible')
  } finally {
    release()
    await previous
  }
  expect(owner.store.getState().runtime.status).toBe('unavailable')
  expect(clientUpdate.store.getState().status).toBe('incompatible')
})

it('cancellation supplies no new compatibility evidence; a confirmed session end clears its old notice', async () => {
  const { owner, fetch } = recovery()
  const dto = bootstrapFixture()
  if (dto.result.status !== 'authenticated') throw Error('fixture')
  dto.result.game = { status: 'no_membership' }
  fetch
    .mockResolvedValueOnce(Response.json(dto))
    .mockResolvedValueOnce(new Response('{'))
    .mockRejectedValueOnce(new DOMException('Cancelled', 'AbortError'))
    .mockResolvedValueOnce(
      Response.json({ code: 'Unavailable' }, { status: 503 }),
    )
    .mockResolvedValueOnce(new Response(null, { status: 204 }))
  await owner.retry()
  await owner.retry()
  await owner.retry(false, 'automatic')
  expect(clientUpdate.store.getState().status).toBe('incompatible')
  expect(await owner.logout()).toBe(false)
  expect(clientUpdate.store.getState().status).toBe('incompatible')
  expect(await owner.logout()).toBe(true)
  expect(owner.store.getState().runtime.status).toBe('anonymous')
  expect(clientUpdate.store.getState().status).toBe('current')
})

it('explicit access loss clears only session compatibility guidance', async () => {
  const { owner, fetch } = recovery()
  fetch.mockResolvedValueOnce(new Response('{'))
  await owner.retry()
  owner.loseAccess()
  expect(owner.store.getState().runtime.status).toBe('anonymous')
  expect(clientUpdate.store.getState().status).toBe('current')
})

it.each(['blocked', 'refreshing'] as const)(
  'keeps the %s deployment notice above wire and local outcomes',
  async (status) => {
    const { owner, fetch, deps } = recovery()
    const update = { status, build: 'other-build' }
    clientUpdate.store.setState(update, true)
    vi.spyOn(deps.platform.pendingCommands!, 'load').mockImplementation(() => {
      throw new DOMException('Storage unavailable', 'SecurityError')
    })
    fetch
      .mockResolvedValueOnce(new Response('{'))
      .mockResolvedValueOnce(Response.json(bootstrapFixture()))
    await owner.retry()
    expect(clientUpdate.store.getState()).toEqual(update)
    await owner.retry()
    expect(clientUpdate.store.getState()).toEqual(update)
    owner.loseAccess()
    expect(clientUpdate.store.getState()).toEqual(update)
  },
)
