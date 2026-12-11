import { expect, it, vi } from 'vitest'
import {
  AlliancesController,
  canDelegate,
  permissionDependencies,
  type AllianceDetail,
} from './alliances'
import type { components } from '../contracts'
const view = {
  binding: { account: 'a', player: 'p', universe: 'u', epoch: 'e' },
  request_id: 'r',
  sampled_at: 0,
  directory: [],
  directory_count: 0,
  alliance: null,
  applications: [],
} satisfies components['schemas']['AllianceView']
function deferred<T>() {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { promise, resolve }
}
it('suppresses stale reads and clears private data on disposal or denied access', async () => {
  const first = deferred<typeof view>(),
    second = deferred<typeof view>()
  const read = vi
    .fn()
    .mockReturnValueOnce(first.promise)
    .mockReturnValueOnce(second.promise)
    .mockResolvedValue(view)
  const controller = new AlliancesController({
    read,
    command: vi.fn(),
    newId: () => 'id',
  })
  const old = controller.refresh(),
    fresh = controller.refresh({ type: 'Directory', search: 'new', offset: 0 })
  second.resolve({ ...view, directory_count: 2 })
  await fresh
  first.resolve({ ...view, directory_count: 1 })
  await old
  expect(controller.store.getState().directory?.directory_count).toBe(2)
  read.mockRejectedValue({ status: 403 })
  await controller.refresh()
  expect(controller.store.getState().view).toBeNull()
  read.mockResolvedValue(view)
  await controller.refresh()
  controller.clear()
  expect(controller.store.getState().view).toBeNull()
})
it('retries uncertain commands with immutable identity and blocks double submissions', async () => {
  const outcome = deferred<null>()
  const command = vi
    .fn()
    .mockReturnValueOnce(outcome.promise)
    .mockResolvedValue({ command_id: 'one', alliance: 'x', revision: 1 })
  const read = vi.fn().mockResolvedValue(view)
  const controller = new AlliancesController({
    read,
    command,
    newId: () => 'one',
  })
  const action = { type: 'Create' as const, name: 'Original', tag: 'TAG' }
  const submitting = controller.run(action)
  action.name = 'Edited'
  expect(await controller.run(action)).toBe(false)
  outcome.resolve(null)
  expect(await submitting).toBe(false)
  expect(controller.store.getState().pending?.action).toMatchObject({
    name: 'Original',
  })
  expect(await controller.run(action)).toBe(false)
  expect(await controller.retry()).toBe(true)
  expect(controller.store.getState().notice).toBe('')
  expect(command.mock.calls[1][0]).toEqual(command.mock.calls[0][0])
  expect(read).toHaveBeenCalledWith({ type: 'Mine' })
  expect(controller.store.getState().pending).toBeNull()
})
it('definitive conflicts permit corrected drafts; disposed commands cannot restore private data', async () => {
  const command = vi.fn().mockRejectedValue({ status: 409 })
  const controller = new AlliancesController({
    read: vi.fn().mockResolvedValue(view),
    command,
    newId: () => 'one',
  })
  expect(await controller.run({ type: 'Leave', alliance: 'a' })).toBe(false)
  expect(controller.store.getState().pending).toBeNull()
  const pending = deferred<null>()
  command.mockReturnValue(pending.promise)
  const run = controller.run({ type: 'Join', alliance: 'a' })
  controller.clear()
  pending.resolve(null)
  await run
  expect(controller.store.getState()).toMatchObject({
    view: null,
    busy: false,
    error: '',
    pending: null,
  })
})
it('derives delegation from grantable rights and enforces dependent permissions', () => {
  const detail = { grantable_permissions: ['ViewMembers'] } as AllianceDetail
  expect(canDelegate(detail, ['ViewMembers'])).toBe(true)
  expect(canDelegate(detail, ['ViewActivity'])).toBe(false)
  expect(permissionDependencies(['ViewActivity'])).toBe(false)
  expect(permissionDependencies(['ProcessApplications'])).toBe(false)
  expect(
    permissionDependencies([
      'ViewActivity',
      'ViewMembers',
      'ProcessApplications',
      'ViewApplications',
    ]),
  ).toBe(true)
})

it('drops private drafts when a fresh response revokes authority', async () => {
  const alliance = {
    summary: { id: 'alliance' },
    permissions: ['ViewMembers', 'ManageRoles'],
    grantable_permissions: ['ViewMembers'],
  } as AllianceDetail
  const read = vi.fn().mockResolvedValue({ ...view, alliance })
  const onAccessLost = vi.fn()
  const controller = new AlliancesController({
    read,
    command: vi.fn(),
    newId: () => 'id',
    onAccessLost,
  })
  await controller.refresh()
  expect(onAccessLost).not.toHaveBeenCalled()
  read.mockResolvedValue({
    ...view,
    alliance: {
      ...alliance,
      permissions: ['ViewMembers'],
      grantable_permissions: [],
    },
  })
  await controller.refresh()
  expect(onAccessLost).toHaveBeenCalledOnce()
  expect(controller.store.getState().view?.alliance?.permissions).toEqual([
    'ViewMembers',
  ])
})

function memberView(): components['schemas']['AllianceView'] {
  return {
    ...view,
    alliance: {
      summary: {
        id: 'alliance',
        universe: 'u',
        tag: 'TAG',
        name: 'Alliance',
        member_count: 1,
        recruitment: 'Open',
      },
      revision: 1,
      leader: 'leader',
      public_text: '',
      permissions: ['ViewMembers', 'ManageRoles', 'AssignRoles'],
      grantable_permissions: ['ViewMembers'],
    },
  }
}
it('recovers an expired board cursor and manual refresh starts at the newest page', async () => {
  const current = memberView()
  const read = vi.fn().mockResolvedValue(current)
  const controller = new AlliancesController({
    read,
    command: vi.fn(),
    newId: () => 'id',
  })
  await controller.refresh()
  read.mockRejectedValueOnce({ status: 409 }).mockResolvedValue(current)
  await controller.refresh({
    type: 'Detail',
    alliance: 'alliance',
    post_before: 'expired',
  })
  expect(read).toHaveBeenLastCalledWith({
    type: 'Detail',
    alliance: 'alliance',
    post_before: null,
  })
  expect(controller.store.getState().view?.alliance).toEqual(current.alliance)
  expect(controller.store.getState().error).toBe('')
  expect(controller.store.getState().notice).toBe(
    'The noticeboard changed. Showing the newest notices.',
  )
  await controller.refresh({
    type: 'Detail',
    alliance: 'alliance',
    post_before: 'valid-page',
  })
  await controller.refresh()
  expect(controller.store.getState().notice).toBe('')
  expect(read).toHaveBeenLastCalledWith({
    type: 'Detail',
    alliance: 'alliance',
    post_before: null,
  })
})
it('role mutations retain unrelated drafts unless the refreshed authority is reduced', async () => {
  const current = memberView()
  const read = vi.fn().mockResolvedValue(current),
    onAccessLost = vi.fn()
  const controller = new AlliancesController({
    read,
    command: vi.fn().mockResolvedValue({
      command_id: 'id',
      alliance: 'alliance',
      revision: 2,
    }),
    newId: () => 'id',
    onAccessLost,
  })
  await controller.refresh()
  for (const action of [
    {
      type: 'SaveRole' as const,
      alliance: 'alliance',
      role: null,
      name: 'Recruiter',
      permissions: [],
      grantable_permissions: [],
    },
    {
      type: 'AssignRoles' as const,
      alliance: 'alliance',
      player: 'another',
      roles: [],
    },
    { type: 'DeleteRole' as const, alliance: 'alliance', role: 'role' },
  ])
    expect(await controller.run(action)).toBe(true)
  expect(onAccessLost).not.toHaveBeenCalled()
  read.mockResolvedValue({
    ...current,
    alliance: {
      ...current.alliance!,
      permissions: ['ViewMembers'],
      grantable_permissions: [],
    },
  })
  expect(
    await controller.run({
      type: 'AssignRoles',
      alliance: 'alliance',
      player: 'p',
      roles: [],
    }),
  ).toBe(true)
  expect(onAccessLost).toHaveBeenCalledOnce()
})
it.each([false, true])(
  'command NotFound rechecks membership before clearing drafts (revoked=%s)',
  async (revoked) => {
    const current = memberView()
    const read = vi.fn().mockResolvedValue(current),
      onAccessLost = vi.fn()
    const controller = new AlliancesController({
      read,
      command: vi.fn().mockRejectedValue(
        Object.assign(new Error('Target no longer available'), {
          status: 404,
        }),
      ),
      newId: () => 'id',
      onAccessLost,
    })
    await controller.refresh()
    read.mockResolvedValue(revoked ? view : current)
    expect(
      await controller.run({
        type: 'Reject',
        alliance: 'alliance',
        application: 'gone',
      }),
    ).toBe(false)
    // Discovery loads independently; membership recovery only rechecks Mine.
    expect(read.mock.calls).toEqual([[{ type: 'Mine' }], [{ type: 'Mine' }]])
    expect(controller.store.getState().view?.alliance).toEqual(
      revoked ? null : current.alliance,
    )
    expect(controller.store.getState().error).toContain(
      'Target no longer available',
    )
    expect(onAccessLost).toHaveBeenCalledTimes(revoked ? 1 : 0)
    expect(controller.store.getState().pending).toBeNull()
  },
)

it('publishing replaces the board with the authoritative page instead of appending to stale notices', async () => {
  const old = memberView()
  const post = (id: string, pinned = false) => ({
    id,
    author: 'p',
    author_name: 'Pilot',
    title: id,
    body: id,
    pinned,
    created_at: 0,
    updated_at: 0,
  })
  old.alliance!.posts = [post('pinned', true), post('rolled-off')]
  const refreshed = {
    ...old,
    alliance: {
      ...old.alliance!,
      revision: 2,
      posts: [post('new'), post('pinned', true)],
      next_post_before: 'server-cursor',
    },
  }
  const read = vi.fn().mockResolvedValueOnce(old).mockResolvedValue(refreshed)
  const controller = new AlliancesController({
    read,
    newId: () => 'publish',
    command: async () => ({
      command_id: 'publish',
      alliance: 'alliance',
      revision: 2,
    }),
  })
  await controller.refresh()
  await controller.run({
    type: 'CreatePost',
    alliance: 'alliance',
    title: 'new',
    body: 'new',
  })
  expect(
    controller.store.getState().view?.alliance?.posts?.map((p) => p.id),
  ).toEqual(['new', 'pinned'])
  expect(controller.store.getState().view?.alliance?.posts?.[1].pinned).toBe(
    true,
  )
  expect(controller.store.getState().view?.alliance?.next_post_before).toBe(
    'server-cursor',
  )
})

const boardPost = (id: string, at: number) => ({
  id,
  author: 'p',
  author_name: 'Pilot',
  title: id,
  body: '',
  pinned: false,
  created_at: at,
  updated_at: at,
})
it('appends older notices without blanking the feed or mixing revisions', async () => {
  const first = memberView()
  first.alliance!.posts = [boardPost('new', 2)]
  first.alliance!.next_post_before = 'older'
  const page = deferred<components['schemas']['AllianceView']>()
  const read = vi
    .fn()
    .mockResolvedValueOnce(first)
    .mockReturnValueOnce(page.promise)
  const controller = new AlliancesController({
    read,
    command: vi.fn(),
    newId: () => 'id',
  })
  await controller.refresh()
  const loading = controller.loadOlder('older')
  expect(
    controller.store.getState().view?.alliance?.posts?.map((p) => p.id),
  ).toEqual(['new'])
  expect(await controller.loadOlder('older')).toBe(false)
  page.resolve({
    ...first,
    alliance: {
      ...first.alliance!,
      posts: [boardPost('old', 1)],
      next_post_before: null,
    },
  })
  expect(await loading).toBe(true)
  expect(
    controller.store.getState().view?.alliance?.posts?.map((p) => p.id),
  ).toEqual(['new', 'old'])
  read.mockResolvedValueOnce({
    ...first,
    alliance: {
      ...first.alliance!,
      revision: 2,
      posts: [boardPost('replacement', 3)],
    },
  })
  await controller.refresh()
  read.mockRejectedValueOnce({ status: 409 }).mockResolvedValueOnce({
    ...first,
    alliance: {
      ...first.alliance!,
      revision: 3,
      posts: [boardPost('fresh', 4)],
      next_post_before: null,
    },
  })
  await controller.loadOlder('older')
  expect(
    controller.store.getState().view?.alliance?.posts?.map((p) => p.id),
  ).toEqual(['fresh'])
  expect(controller.store.getState().notice).toContain(
    'Showing the newest notices',
  )
})
it('retains the feed on an older-page transport failure but clears it on lost access', async () => {
  const first = memberView()
  first.alliance!.posts = [boardPost('new', 2)]
  first.alliance!.next_post_before = 'older'
  const read = vi
    .fn()
    .mockResolvedValueOnce(first)
    .mockRejectedValueOnce({ status: 503 })
    .mockRejectedValueOnce({ status: 403 })
  const lost = vi.fn()
  const controller = new AlliancesController({
    read,
    command: vi.fn(),
    newId: () => 'id',
    onAccessLost: lost,
  })
  await controller.refresh()
  expect(await controller.loadOlder('older')).toBe(false)
  expect(controller.store.getState().view?.alliance?.posts?.[0].id).toBe('new')
  expect(await controller.loadOlder('older')).toBe(false)
  expect(controller.store.getState().view).toBeNull()
  expect(lost).toHaveBeenCalledOnce()
})

it('keeps a slow command allocation independent of view refreshes and refreshes the latest selection after acknowledgment', async () => {
  const clock = deferred<string>(),
    receipt = deferred<{
      command_id: string
      alliance: string
      revision: number
    }>()
  const submitting = deferred<void>()
  const command = vi.fn(async () => {
    submitting.resolve()
    return receipt.promise
  })
  const read = vi.fn().mockResolvedValue(view)
  const controller = new AlliancesController({
    newId: () => clock.promise,
    command,
    read,
  })
  const action = { type: 'Create' as const, name: 'Original', tag: 'ONE' }
  const result = controller.run(action)
  expect(controller.store.getState().busy).toBe(true)
  const directory = { type: 'Directory' as const, search: 'next', offset: 0 }
  await controller.refresh(directory)
  expect(await controller.run(action)).toBe(false)
  action.name = 'Changed'
  clock.resolve('v7')
  await submitting.promise
  expect(command).toHaveBeenCalledExactlyOnceWith({
    command_id: 'v7',
    expected_revision: null,
    action: { type: 'Create', name: 'Original', tag: 'ONE' },
  })
  await controller.refresh(directory)
  receipt.resolve({ command_id: 'v7', alliance: 'a', revision: 1 })
  expect(await result).toBe(true)
  expect(controller.store.getState()).toMatchObject({
    busy: false,
    pending: null,
    loading: false,
  })
  expect(read.mock.calls.slice(-2)).toEqual([[directory], [{ type: 'Mine' }]])
})

it('revoked access cancels an unregistered alliance action without releasing the next owner', async () => {
  const old = deferred<string>(),
    fresh = deferred<string>()
  const newId = vi
    .fn()
    .mockReturnValueOnce(old.promise)
    .mockReturnValueOnce(fresh.promise)
  const command = vi
    .fn()
    .mockResolvedValue({ command_id: 'fresh', alliance: 'a', revision: 1 })
  const read = vi
    .fn()
    .mockRejectedValueOnce({ status: 403 })
    .mockResolvedValue(view)
  const controller = new AlliancesController({ newId, command, read })
  const action = { type: 'Join' as const, alliance: 'a' }
  const first = controller.run(action)
  expect(await controller.refresh()).toBe(false)
  const second = controller.run(action)
  old.resolve('old')
  expect(await first).toBe(false)
  expect(controller.store.getState().busy).toBe(true)
  expect(command).not.toHaveBeenCalled()
  fresh.resolve('fresh')
  expect(await second).toBe(true)
  expect(command).toHaveBeenCalledTimes(1)
})

it('a refused command cannot strand a refresh that began during ID allocation', async () => {
  const clock = deferred<string>(),
    reading = deferred<typeof view>()
  const controller = new AlliancesController({
    newId: () => clock.promise,
    read: () => reading.promise,
    command: async () => {
      throw { status: 409 }
    },
  })
  const send = controller.run({ type: 'Join', alliance: 'a' })
  const refresh = controller.refresh()
  clock.resolve('order')
  expect(await send).toBe(false)
  reading.resolve(view)
  expect(await refresh).toBe(true)
  expect(controller.store.getState()).toMatchObject({
    busy: false,
    loading: false,
    pending: null,
    view,
  })
})

it('reloads current review access after another reviewer changes the alliance revision', async () => {
  const read = vi.fn().mockResolvedValue(view)
  const controller = new AlliancesController({
    read,
    command: vi.fn().mockRejectedValue({ status: 409 }),
    newId: () => 'review',
  })
  await controller.refresh()
  expect(
    await controller.run(
      { type: 'Accept', alliance: 'alliance', application: 'submitted' },
      3,
    ),
  ).toBe(false)
  expect(read).toHaveBeenCalledTimes(2)
  expect(controller.store.getState()).toMatchObject({
    view,
    pending: null,
    failure: { operation: 'Accept', status: 409 },
  })
})

it('navigation during a decision and its recovery read preserves the rejection on the original application', async () => {
  const decision = deferred<null>()
  const recovery = deferred<typeof view>()
  const startedRecovery = deferred<boolean>()
  const read = vi
    .fn()
    .mockResolvedValueOnce(view)
    .mockImplementationOnce(() => {
      startedRecovery.resolve(true)
      return recovery.promise
    })
    .mockResolvedValue(view)
  const c = new AlliancesController({
    read,
    command: async () => {
      await decision.promise
      throw { status: 409 }
    },
    newId: () => 'review',
  })
  await c.refresh()
  const first = c.run(
    { type: 'Reject', alliance: 'alliance', application: 'first' },
    1,
  )
  c.enterWorkspace()
  decision.resolve(null)
  await startedRecovery.promise
  c.enterWorkspace()
  expect(read).toHaveBeenCalledTimes(2)
  recovery.resolve(view)
  expect(await first).toBe(false)
  expect(c.store.getState().error).toBeTruthy()
  await c.refresh({ type: 'Mine' })
  expect(c.store.getState().lastReviewFailure).toMatchObject({
    operation: 'Reject',
    application: 'first',
    status: 409,
  })
})

it('retains a retry and its clock guidance on the specific application when the server rejects a future command ID', async () => {
  const action = {
    type: 'Accept',
    alliance: 'alliance',
    application: 'first',
  } as const
  const c = new AlliancesController({
    read: vi.fn().mockResolvedValue(view),
    newId: () => 'original',
    command: vi
      .fn()
      .mockRejectedValue({ status: 409, code: 'COMMAND_IN_FUTURE' }),
  })
  await c.run(action, 1)
  expect(c.store.getState()).toMatchObject({
    pending: { action, command_id: 'original' },
    failure: {
      application: 'first',
      operation: 'Accept',
      condition: 'COMMAND_IN_FUTURE',
      recoveryMessage: expect.stringContaining('server clock'),
    },
  })
})

it('keeps the last membership and a rejected war command visible until the player acts', async () => {
  const current = memberView()
  const read = vi.fn().mockResolvedValue(current)
  const lost = vi.fn()
  const c = new AlliancesController({
    read,
    newId: () => 'offer',
    command: vi.fn().mockRejectedValue({ status: 409 }),
    onAccessLost: lost,
  })
  await c.refresh()
  await c.run({ type: 'OfferPeace', alliance: 'alliance', war: 'war' })
  const { error, failure } = c.store.getState()
  expect(failure?.operation).toBe('OfferPeace')
  const next = deferred<typeof current>()
  read.mockReturnValueOnce(next.promise)
  const background = c.refreshMembership()
  expect(c.store.getState()).toMatchObject({
    error,
    failure,
    view: current,
    loading: true,
  })
  next.resolve(current)
  await background
  expect(c.store.getState()).toMatchObject({ error, failure, loading: false })
  read.mockRejectedValueOnce({ status: 503 })
  await c.refreshMembership()
  expect(c.store.getState()).toMatchObject({
    error,
    failure,
    view: current,
    refreshFailure: { operation: 'Mine', status: 503 },
  })
  await c.refreshMembership()
  expect(c.store.getState()).toMatchObject({
    error,
    failure,
    view: current,
    refreshFailure: undefined,
  })
  read.mockRejectedValueOnce({ status: 403 })
  await c.refreshMembership()
  expect(c.store.getState()).toMatchObject({
    view: null,
    failure: { operation: 'Mine', status: 403 },
  })
  expect(lost).toHaveBeenCalledOnce()
})

it('preserves a cursor recovery notice over a background membership read', async () => {
  const current = memberView()
  const read = vi.fn().mockResolvedValue(current)
  const c = new AlliancesController({
    read,
    newId: () => 'id',
    command: vi.fn(),
  })
  read.mockRejectedValueOnce({ status: 409 })
  await c.refresh({ type: 'Detail', alliance: 'alliance', post_before: 'old' })
  await c.refreshMembership()
  expect(c.store.getState().notice).toContain('newest notices')
})

it.each(['Mine', 'Directory', 'Directory companion'] as const)(
  'an unbound %s read retains the previous view, private drafts and an uncertain order',
  async (missing) => {
    const current = memberView()
    const originalDirectory = {
      ...current,
      directory: [current.alliance!.summary],
      directory_count: 1,
    }
    const read = vi.fn().mockResolvedValue(current)
    const command = vi.fn().mockResolvedValueOnce(null).mockResolvedValue({
      command_id: 'same-id',
      revision: 2,
      alliance: 'alliance',
    })
    const lost = vi.fn()
    const c = new AlliancesController({
      read,
      command,
      newId: () => 'same-id',
      onAccessLost: lost,
    })
    const directory = {
      type: 'Directory',
      search: 'previous',
      offset: 0,
    } as const
    read.mockResolvedValueOnce(originalDirectory)
    await c.refresh(directory)
    const action = {
      type: 'OfferPeace',
      alliance: 'alliance',
      war: 'war',
    } as const
    expect(await c.run(action)).toBe(false)
    const order = c.store.getState().pending
    if (missing === 'Directory companion')
      read.mockResolvedValueOnce({
        ...originalDirectory,
        directory: [],
        directory_count: 0,
      })
    read.mockResolvedValueOnce(null)
    await c.refresh(
      missing === 'Mine' ? { type: 'Mine' } : { ...directory, search: 'new' },
    )
    expect(c.store.getState()).toMatchObject({
      view: current,
      directory: { directory: originalDirectory.directory },
      pending: order,
      refreshFailure: {
        status: 0,
        condition: `No ${missing === 'Directory' ? 'Directory' : 'Mine'} response matched the current game session.`,
      },
    })
    expect(lost).not.toHaveBeenCalled()
    expect(await c.retry()).toBe(true)
    expect(command.mock.calls[1][0]).toEqual(command.mock.calls[0][0])
  },
)
