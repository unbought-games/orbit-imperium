import { afterEach, it, expect, vi } from 'vitest'
import { RuntimeController } from './runtime-controller'
import { browserDependencies, prepareRuntime } from './runtime'
import { bootstrapFixture } from '../test-support/bootstrap'
import type { Bootstrap } from '../client-model/bootstrap'
import { HttpError } from './http'
import { clientUpdate } from './client-update'
import { ContractDataError } from '../client-model/contract-error'

afterEach(() => {
  clientUpdate.store.setState({ status: 'current' }, true)
  vi.unstubAllGlobals()
})

it.each(['manual', 'automatic'] as const)(
  'a %s recovery offers reload for unreadable data without a build header, then clears it on a valid response',
  async (source) => {
    const owner = new RuntimeController(
      { status: 'unavailable', signupEnabled: false },
      browserDependencies(),
    )
    const invalid =
      source === 'automatic'
        ? Response.json({ version: 99 })
        : new Response('{')
    vi.stubGlobal(
      'fetch',
      vi
        .fn()
        .mockResolvedValueOnce(invalid)
        .mockResolvedValueOnce(
          Response.json({
            version: 1,
            signup_enabled: true,
            result: { status: 'anonymous' },
          }),
        ),
    )

    await owner.retry(false, source)
    expect(clientUpdate.store.getState().status).toBe('incompatible')
    expect(owner.store.getState().runtime.status).toBe('unavailable')
    await owner.retry(false, source)
    expect(owner.store.getState().runtime.status).toBe('anonymous')
    expect(clientUpdate.store.getState().status).toBe('current')
  },
)

it.each([false, true])(
  'a completed authentication with unreadable data suspends the old account without a credential error (signup=%s)',
  async (signup) => {
    const deps = browserDependencies()
    const initial = await prepareRuntime(bootstrapFixture(), 'document', deps)
    const accepted = vi.fn(async () => {
      throw new ContractDataError('Bootstrap')
    })
    const owner = new RuntimeController(initial, deps, {
      bootstrap: accepted,
      loginBootstrap: accepted,
      signupBootstrap: accepted,
      logout: vi.fn(),
    })
    await owner.authenticate(signup, 'other-player', 'password')
    expect(clientUpdate.store.getState().status).toBe('incompatible')
    expect(owner.store.getState()).toMatchObject({
      runtime: { status: 'unavailable' },
      busy: false,
      message: '',
    })
    if (initial.status !== 'authenticated' || initial.game.status !== 'ready')
      throw Error('fixture')
    expect(initial.game.model.ready).toBe(false)
    await owner.retry()
    expect(owner.store.getState().message).toBe('')
  },
)

it('does not infer closed signup from a forbidden request', async () => {
  const owner = new RuntimeController(
    { status: 'anonymous', signupEnabled: true },
    browserDependencies(),
    {
      bootstrap: vi.fn(),
      loginBootstrap: vi.fn(),
      signupBootstrap: async () => {
        throw new HttpError(403, 'Forbidden')
      },
      logout: vi.fn(),
    },
  )
  await owner.authenticate(true, 'player', 'password')
  expect(owner.store.getState().runtime.signupEnabled).toBe(true)
  expect(owner.store.getState().message).not.toMatch(/signup is closed/i)
  expect(owner.store.getState().message).toMatch(/blocked/i)
  expect(owner.store.getState().busy).toBe(false)
})
function deferred<T>() {
  let resolve!: (v: T) => void
  const promise = new Promise<T>((r) => {
    resolve = r
  })
  return { promise, resolve }
}
it('a delayed retry cannot restore a signed-out session', async () => {
  const deps = browserDependencies()
  const initial = await prepareRuntime(bootstrapFixture(), 'document', deps)
  const pending = deferred<Bootstrap>()
  const api = {
    bootstrap: () => pending.promise,
    loginBootstrap: vi.fn(),
    signupBootstrap: vi.fn(),
    logout: vi.fn(async () => {}),
  }
  const owner = new RuntimeController(initial, deps, api)
  const retry = owner.retry()
  await owner.logout()
  pending.resolve(bootstrapFixture())
  await retry
  expect(owner.store.getState().runtime.status).toBe('anonymous')
  expect(owner.store.getState().busy).toBe(false)
})
it('restoring a cached page immediately suspends old gameplay until authentication is checked', async () => {
  const deps = browserDependencies()
  const initial = await prepareRuntime(bootstrapFixture(), 'document', deps)
  const pending = deferred<Bootstrap>()
  const owner = new RuntimeController(initial, deps, {
    bootstrap: () => pending.promise,
    loginBootstrap: vi.fn(),
    signupBootstrap: vi.fn(),
    logout: vi.fn(),
  })
  const retry = owner.retry(true)
  expect(owner.store.getState().runtime.status).toBe('unavailable')
  if (initial.status === 'authenticated' && initial.game.status === 'ready')
    expect(initial.game.model.ready).toBe(false)
  pending.resolve({
    version: 1,
    signup_enabled: false,
    result: { status: 'anonymous' },
  })
  await retry
  expect(owner.store.getState().runtime.status).toBe('anonymous')
})

it.each([false, true])(
  'preserves explicit sign-in intent across unavailable retries (signup=%s)',
  async (signup) => {
    const deps = browserDependencies()
    const payload = bootstrapFixture(4),
      unavailable = structuredClone(payload)
    if (unavailable.result.status !== 'authenticated') throw Error('fixture')
    unavailable.result.game = { status: 'unavailable', code: 'Unavailable' }
    const api = {
      bootstrap: vi.fn(async () => payload),
      loginBootstrap: vi.fn(async () => unavailable),
      signupBootstrap: vi.fn(async () => unavailable),
      logout: vi.fn(async () => {}),
    }
    const owner = new RuntimeController(
      { status: 'anonymous', signupEnabled: true },
      deps,
      api,
    )
    await owner.authenticate(signup, 'player', 'password')
    api.bootstrap.mockResolvedValueOnce(unavailable).mockResolvedValueOnce({
      version: 1,
      signup_enabled: true,
      result: { status: 'unavailable', code: 'Unavailable' },
    })
    await owner.retry()
    await owner.retry()
    await owner.retry()
    const runtime = owner.store.getState().runtime
    expect(runtime.status).toBe('authenticated')
    if (runtime.status === 'authenticated') {
      expect(runtime.game.status).toBe('ready')
      expect(runtime.source).toBe(signup ? 'signup' : 'login')
    }
    await owner.retry(true)
    const restored = owner.store.getState().runtime
    if (restored.status === 'authenticated')
      expect(restored.source).toBe('retry')
  },
)
it.each([
  'different_session',
  'different_account',
  'logout',
  'anonymous',
] as const)(
  'does not transfer pending login intent after %s',
  async (change) => {
    const deps = browserDependencies()
    const payload = bootstrapFixture(4),
      unavailable = structuredClone(payload)
    if (
      unavailable.result.status !== 'authenticated' ||
      payload.result.status !== 'authenticated'
    )
      throw Error('fixture')
    unavailable.result.game = { status: 'unavailable', code: 'Unavailable' }
    const api = {
      bootstrap: vi.fn(async () => payload),
      loginBootstrap: vi.fn(async () => unavailable),
      signupBootstrap: vi.fn(async () => unavailable),
      logout: vi.fn(async () => {}),
    }
    const owner = new RuntimeController(
      { status: 'anonymous', signupEnabled: true },
      deps,
      api,
    )
    await owner.authenticate(false, 'player', 'password')
    if (change === 'logout') await owner.logout()
    if (change === 'anonymous') {
      api.bootstrap.mockResolvedValueOnce({
        version: 1,
        signup_enabled: true,
        result: { status: 'anonymous' },
      })
      await owner.retry()
    }
    if (change === 'different_session')
      payload.result.session.csrf = 'other-session'
    if (change === 'different_account')
      payload.result.session.account = '00000000-0000-4000-8000-000000000099'
    await owner.retry()
    const runtime = owner.store.getState().runtime
    if (runtime.status === 'authenticated') expect(runtime.source).toBe('retry')
    else throw Error('lost auth')
  },
)

function recoveryFixture() {
  const deps = browserDependencies()
  let online = true
  deps.platform.monotonicNowMs = () => Date.now()
  deps.platform.isOnline = () => online
  const api = {
    bootstrap: vi.fn(async () => bootstrapFixture(4)),
    loginBootstrap: vi.fn(),
    signupBootstrap: vi.fn(),
    logout: vi.fn(),
  }
  const owner = new RuntimeController(
    { status: 'unavailable', signupEnabled: true },
    deps,
    api,
  )
  return {
    owner,
    api,
    setOnline: (value: boolean) => {
      online = value
    },
  }
}

it('starts the preparation backoff after a held bootstrap response settles', async () => {
  vi.useFakeTimers()
  const { owner, api } = recoveryFixture()
  const held = deferred<Bootstrap>()
  const preparation = bootstrapFixture(4)
  if (preparation.result.status !== 'authenticated') throw Error('fixture')
  preparation.result.game = { status: 'unavailable', code: 'Unavailable' }
  api.bootstrap.mockReturnValueOnce(held.promise)
  const recovery = owner.startRecovery()
  try {
    await vi.advanceTimersByTimeAsync(1000)
    expect(api.bootstrap).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(2000)
    expect(api.bootstrap).toHaveBeenCalledTimes(1)
    held.resolve(preparation)
    await vi.advanceTimersByTimeAsync(0)
    expect(owner.store.getState().runtime).toMatchObject({
      status: 'authenticated',
      game: { status: 'unavailable' },
    })
    await vi.advanceTimersByTimeAsync(1999)
    expect(api.bootstrap).toHaveBeenCalledTimes(1)
    await vi.advanceTimersByTimeAsync(1)
    expect(api.bootstrap).toHaveBeenCalledTimes(2)
    expect(owner.store.getState().runtime).toMatchObject({
      status: 'authenticated',
      game: { status: 'ready' },
    })
  } finally {
    recovery.stop()
    vi.useRealTimers()
  }
})

it('recovers a temporary bootstrap outage with bounded backoff and stops after success', async () => {
  vi.useFakeTimers()
  const { owner, api } = recoveryFixture()
  api.bootstrap
    .mockRejectedValueOnce(new HttpError(503, 'Unavailable'))
    .mockResolvedValueOnce({
      version: 1,
      signup_enabled: true,
      result: { status: 'unavailable', code: 'Unavailable' },
    })
  const recovery = owner.startRecovery()
  try {
    await vi.advanceTimersByTimeAsync(999)
    expect(api.bootstrap).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(1)
    expect(api.bootstrap).toHaveBeenCalledTimes(1)
    expect(owner.store.getState().runtime.status).toBe('unavailable')
    await vi.advanceTimersByTimeAsync(2000)
    expect(api.bootstrap).toHaveBeenCalledTimes(2)
    await vi.advanceTimersByTimeAsync(4000)
    expect(owner.store.getState().runtime.status).toBe('authenticated')
    await vi.advanceTimersByTimeAsync(120000)
    expect(api.bootstrap).toHaveBeenCalledTimes(3)
  } finally {
    recovery.stop()
    vi.useRealTimers()
  }
})

it('waits while offline, wakes on foreground, respects Retry-After and cancels on disposal', async () => {
  vi.useFakeTimers()
  const { owner, api, setOnline } = recoveryFixture()
  setOnline(false)
  api.bootstrap.mockRejectedValueOnce(new HttpError(503, 'Unavailable', 30000))
  const recovery = owner.startRecovery()
  try {
    await vi.advanceTimersByTimeAsync(31000)
    expect(api.bootstrap).not.toHaveBeenCalled()
    setOnline(true)
    recovery.wake()
    await vi.advanceTimersByTimeAsync(0)
    expect(api.bootstrap).toHaveBeenCalledTimes(1)
    recovery.wake()
    await vi.advanceTimersByTimeAsync(29999)
    expect(api.bootstrap).toHaveBeenCalledTimes(1)
    recovery.stop()
    await vi.advanceTimersByTimeAsync(100000)
    expect(api.bootstrap).toHaveBeenCalledTimes(1)
  } finally {
    recovery.stop()
    vi.useRealTimers()
  }
})

it('does not overlap recovery requests or restore access after a concurrent sign-out', async () => {
  vi.useFakeTimers()
  const { owner, api } = recoveryFixture()
  const pending = deferred<Bootstrap>()
  api.bootstrap.mockReturnValueOnce(pending.promise)
  const recovery = owner.startRecovery()
  try {
    await vi.advanceTimersByTimeAsync(1000)
    recovery.wake()
    await vi.advanceTimersByTimeAsync(120000)
    expect(api.bootstrap).toHaveBeenCalledTimes(1)
    owner.loseAccess()
    pending.resolve(bootstrapFixture(4))
    await vi.advanceTimersByTimeAsync(120000)
    expect(owner.store.getState().runtime.status).toBe('anonymous')
    expect(api.bootstrap).toHaveBeenCalledTimes(1)
  } finally {
    recovery.stop()
    vi.useRealTimers()
  }
})

it.each([
  'Unavailable',
  'InvalidBootstrap',
  'MembershipUnavailable',
  'UnsupportedProtocol',
] as const)(
  'automatically retries only transient game preparation failures (%s)',
  async (code) => {
    vi.useFakeTimers()
    const { owner, api } = recoveryFixture()
    const payload = bootstrapFixture(4)
    if (payload.result.status !== 'authenticated') throw Error('fixture')
    owner.store.setState({
      runtime: {
        status: 'authenticated',
        signupEnabled: true,
        source: 'document',
        session: payload.result.session,
        game: { status: 'unavailable', code },
      },
    })
    const recovery = owner.startRecovery()
    try {
      await vi.advanceTimersByTimeAsync(1000)
      expect(api.bootstrap).toHaveBeenCalledTimes(
        code === 'Unavailable' ? 1 : 0,
      )
    } finally {
      recovery.stop()
      vi.useRealTimers()
    }
  },
)

it('caps prolonged outage backoff at thirty seconds and stops on a confirmed anonymous session', async () => {
  vi.useFakeTimers()
  const { owner, api } = recoveryFixture()
  const start = Date.now(),
    calls: number[] = []
  api.bootstrap.mockImplementation(async () => {
    calls.push(Date.now() - start)
    return {
      version: 1,
      signup_enabled: true,
      result: { status: 'unavailable', code: 'Unavailable' },
    }
  })
  const recovery = owner.startRecovery()
  try {
    await vi.advanceTimersByTimeAsync(91000)
    expect(calls).toEqual([1000, 3000, 7000, 15000, 31000, 61000, 91000])
    api.bootstrap.mockResolvedValueOnce({
      version: 1,
      signup_enabled: true,
      result: { status: 'anonymous' },
    })
    await vi.advanceTimersByTimeAsync(30000)
    expect(owner.store.getState().runtime.status).toBe('anonymous')
    const count = api.bootstrap.mock.calls.length
    recovery.wake()
    await vi.advanceTimersByTimeAsync(120000)
    expect(api.bootstrap).toHaveBeenCalledTimes(count)
  } finally {
    recovery.stop()
    vi.useRealTimers()
  }
})

it.each([
  new HttpError(503, 'Unavailable'),
  new TypeError('Failed to fetch'),
  new DOMException('Request timed out', 'TimeoutError'),
])('keeps automatic recovery quiet after %s', async (error) => {
  vi.useFakeTimers()
  const { owner, api } = recoveryFixture()
  api.bootstrap.mockRejectedValue(error)
  const changes: { busy: boolean; message: string }[] = []
  const unsubscribe = owner.store.subscribe(({ busy, message }) => {
    changes.push({ busy, message })
  })
  const recovery = owner.startRecovery()
  try {
    await vi.advanceTimersByTimeAsync(7000)
    expect(api.bootstrap).toHaveBeenCalledTimes(3)
    expect(changes.every(({ busy, message }) => !busy && message === '')).toBe(
      true,
    )
    expect(owner.store.getState()).toMatchObject({ busy: false, message: '' })
    // An explicit retry retains its error feedback.
    await owner.retry()
    expect(owner.store.getState().message).toBe(
      'Unable to connect. Please retry.',
    )
  } finally {
    recovery.stop()
    unsubscribe()
    vi.useRealTimers()
  }
})

it('lets manual retry supersede background work without losing its busy state', async () => {
  vi.useFakeTimers()
  const { owner, api } = recoveryFixture()
  const background = deferred<Bootstrap>(),
    manual = deferred<Bootstrap>()
  api.bootstrap
    .mockReturnValueOnce(background.promise)
    .mockReturnValueOnce(manual.promise)
  const recovery = owner.startRecovery()
  try {
    await vi.advanceTimersByTimeAsync(1000)
    expect(owner.store.getState().busy).toBe(false)
    const retry = owner.retry()
    expect(owner.store.getState().busy).toBe(true)
    background.resolve(bootstrapFixture(4))
    await vi.advanceTimersByTimeAsync(10000)
    expect(owner.store.getState()).toMatchObject({
      busy: true,
      runtime: { status: 'unavailable' },
    })
    expect(api.bootstrap).toHaveBeenCalledTimes(2)
    manual.resolve(bootstrapFixture(4))
    await retry
    expect(owner.store.getState()).toMatchObject({
      busy: false,
      runtime: { status: 'authenticated' },
    })
  } finally {
    recovery.stop()
    vi.useRealTimers()
  }
})

it.each(['retry', 'login'] as const)(
  'clears a stale Retry-After after a successful %s that still needs game preparation',
  async (source) => {
    vi.useFakeTimers()
    const { owner, api } = recoveryFixture()
    const preparing = bootstrapFixture(4)
    if (preparing.result.status !== 'authenticated') throw Error('fixture')
    preparing.result.game = { status: 'unavailable', code: 'Unavailable' }
    api.bootstrap.mockRejectedValueOnce(
      new HttpError(503, 'Unavailable', 60000),
    )
    const recovery = owner.startRecovery()
    try {
      await vi.advanceTimersByTimeAsync(1000)
      expect(api.bootstrap).toHaveBeenCalledTimes(1)
      if (source === 'retry') {
        api.bootstrap.mockResolvedValueOnce(preparing)
        await owner.retry()
      } else {
        api.loginBootstrap.mockResolvedValueOnce(preparing)
        await owner.authenticate(false, 'player', 'password')
      }
      expect(owner.store.getState().runtime).toMatchObject({
        status: 'authenticated',
        game: { status: 'unavailable' },
      })
      const calls = api.bootstrap.mock.calls.length
      await vi.advanceTimersByTimeAsync(1999)
      expect(api.bootstrap).toHaveBeenCalledTimes(calls)
      await vi.advanceTimersByTimeAsync(1)
      expect(api.bootstrap).toHaveBeenCalledTimes(calls + 1)
      expect(owner.store.getState().runtime).toMatchObject({
        status: 'authenticated',
        game: { status: 'ready' },
      })
    } finally {
      recovery.stop()
      vi.useRealTimers()
    }
  },
)

it('does not let a stale bootstrap response clear a newer Retry-After', async () => {
  vi.useFakeTimers()
  const { owner, api } = recoveryFixture()
  const background = deferred<Bootstrap>()
  api.bootstrap
    .mockReturnValueOnce(background.promise)
    .mockRejectedValueOnce(new HttpError(503, 'Unavailable', 60000))
  const recovery = owner.startRecovery()
  try {
    await vi.advanceTimersByTimeAsync(1000)
    await owner.retry()
    background.resolve(bootstrapFixture(4))
    await vi.advanceTimersByTimeAsync(59999)
    expect(api.bootstrap).toHaveBeenCalledTimes(2)
    expect(owner.store.getState().runtime.status).toBe('unavailable')
    await vi.advanceTimersByTimeAsync(1)
    expect(api.bootstrap).toHaveBeenCalledTimes(3)
    expect(owner.store.getState().runtime).toMatchObject({
      status: 'authenticated',
      game: { status: 'ready' },
    })
  } finally {
    recovery.stop()
    vi.useRealTimers()
  }
})
