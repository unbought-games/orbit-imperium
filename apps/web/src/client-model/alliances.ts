import { confirmedAllianceView, MissingAllianceResponse } from './alliance-read'
import { identityProblem, futureCommand } from './command-window'
import { createStore } from 'zustand/vanilla'
import type { components } from '../contracts'
type S = components['schemas']
export type AllianceDetail = S['AllianceDetail']
export type AllianceAction = S['AllianceAction']
export type AlliancePermission = S['AlliancePermission']
export type AllianceRequest = Omit<S['AllianceCommandRequest'], 'context'>
export const warCommands = new Set([
  'DeclareWar',
  'OfferPeace',
  'AcceptPeace',
  'DeclinePeace',
  'SurrenderWar',
])

export const permissionLabels: Record<AlliancePermission, string> = {
  ViewMembers: 'View roster',
  ViewActivity: 'View coarse activity',
  ViewApplications: 'View applications',
  ProcessApplications: 'Accept and reject applications',
  EditProfile: 'Edit alliance profile',
  ManageRecruitment: 'Manage recruitment',
  PublishPosts: 'Publish notices',
  SendCircular: 'Send alliance circulars',
  ManageWars: 'Declare war, negotiate peace and surrender',
  ManagePosts: 'Edit and delete others’ notices',
  PinPosts: 'Pin notices',
  ManageRoles: 'Create and edit roles',
  AssignRoles: 'Assign roles',
  KickMembers: 'Remove members',
  ViewAudit: 'View audit history',
}
export const can = (detail: AllianceDetail, permission: AlliancePermission) =>
  detail.permissions.includes(permission)
export function canDelegate(
  detail: AllianceDetail,
  permissions: AlliancePermission[],
) {
  return permissions.every((p) => detail.grantable_permissions.includes(p))
}
export function permissionDependencies(permissions: AlliancePermission[]) {
  return (
    (!permissions.includes('ViewActivity') ||
      permissions.includes('ViewMembers')) &&
    (!permissions.includes('ProcessApplications') ||
      permissions.includes('ViewApplications'))
  )
}
function errorMessage(error: unknown) {
  return error instanceof Error
    ? error.message
    : 'Alliance request failed. Try again.'
}
function statusCode(error: unknown): number {
  return typeof error === 'object' && error !== null && 'status' in error
    ? Number(error.status)
    : 0
}
function newestPage(query: S['AllianceQuery']): S['AllianceQuery'] {
  return query.type === 'Detail' ? { ...query, post_before: null } : query
}
function accessLost(error: unknown) {
  return (
    typeof error === 'object' &&
    error !== null &&
    (('status' in error && [401, 403, 404].includes(Number(error.status))) ||
      ('code' in error && error.code === 'EpochChanged'))
  )
}
export type AllianceFailure = {
  recoveryMessage?: string
  application?: string
  operation: string
  status: number
  condition: string
}
function reviewTarget(action: AllianceAction) {
  return action.type === 'Accept' || action.type === 'Reject'
    ? action.application
    : undefined
}
function allianceFailure(operation: string, error: unknown): AllianceFailure {
  const status = statusCode(error)
  const condition = status
    ? `HTTP ${status}`
    : error instanceof MissingAllianceResponse
      ? error.condition
      : error instanceof Error
        ? error.name
        : 'Missing response'
  return { operation, status, condition }
}
export class AlliancesController {
  readonly store = createStore<{
    view: S['AllianceView'] | null
    directory: Pick<S['AllianceView'], 'directory' | 'directory_count'> | null
    loading: boolean
    busy: boolean
    error: string
    failure?: AllianceFailure
    refreshFailure?: AllianceFailure
    lastReviewFailure?: AllianceFailure
    notice: string
    pending: AllianceRequest | null
  }>(() => ({
    view: null,
    directory: null,
    loading: false,
    busy: false,
    error: '',
    notice: '',
    pending: null,
  }))
  private commandGeneration = 0
  private readGeneration = 0
  private settling: AllianceRequest | null = null
  private workspaceRefreshQueued = false
  private query: S['AllianceQuery'] = { type: 'Mine' }
  constructor(
    private readonly ports: {
      read: (query: S['AllianceQuery']) => Promise<S['AllianceView'] | null>
      command: (
        request: AllianceRequest,
      ) => Promise<S['AllianceCommandResult'] | null>
      newId: () => string | Promise<string>
      onAccessLost?: () => void
    },
  ) {}
  clear() {
    this.ports.onAccessLost?.()
    this.commandGeneration++
    this.readGeneration++
    this.settling = null
    this.workspaceRefreshQueued = false
    this.store.setState({
      failure: undefined,
      refreshFailure: undefined,
      lastReviewFailure: undefined,
      view: null,
      directory: null,
      loading: false,
      busy: false,
      pending: null,
      error: '',
      notice: '',
    })
  }
  /** The command owns its authoritative Mine read through the end of settlement. */
  enterWorkspace() {
    const { pending, loading } = this.store.getState()
    if (this.settling || pending) {
      this.workspaceRefreshQueued = true
      if (!pending && loading)
        this.store.setState({ view: null, directory: null })
      return
    }
    void this.refresh({ type: 'Mine' })
  }
  refreshMembership() {
    if (this.settling || this.store.getState().pending) {
      this.workspaceRefreshQueued = true
      return
    }
    const current = this.store.getState().view?.alliance
    return this.load({ type: 'Mine' }, current, 'background')
  }
  refresh(query?: S['AllianceQuery']) {
    return this.load(
      query ?? newestPage(this.query),
      this.store.getState().view?.alliance,
    )
  }
  loadOlder(cursor: string) {
    const { view, loading, busy, pending } = this.store.getState()
    const previous = view?.alliance
    if (
      loading ||
      busy ||
      pending ||
      !previous ||
      previous.next_post_before !== cursor
    )
      return Promise.resolve(false)
    return this.load(
      { type: 'Detail', alliance: previous.summary.id, post_before: cursor },
      previous,
      'older',
    )
  }
  private async load(
    query: S['AllianceQuery'],
    previous?: AllianceDetail | null,
    mode: 'refresh' | 'older' | 'preserve-board' | 'background' = 'refresh',
  ): Promise<boolean> {
    this.query = query
    const generation = ++this.readGeneration
    const previousState = this.store.getState()
    const previousView = previousState.view
    const append = mode === 'older'
    const background = mode === 'background'
    const preserveBoard = mode === 'preserve-board' || background
    const retain = append || preserveBoard
    this.store.setState({
      loading: true,
      view: retain ? previousView : null,
      directory: null,
      ...(!background &&
        !previousState.pending && {
          error: '',
          failure: undefined,
          notice: '',
          refreshFailure: undefined,
        }),
    })
    try {
      let response: S['AllianceView'] | null
      let recoveredCursor = false
      try {
        response = await this.ports.read(query)
      } catch (error) {
        if (generation !== this.readGeneration) return false
        if (
          query.type !== 'Detail' ||
          !query.post_before ||
          statusCode(error) !== 409
        )
          throw error
        // A board revision invalidates old page cursors. Recover once from a
        // fresh first page, never keep replaying the invalid cursor.
        query = newestPage(query)
        this.query = query
        response = await this.ports.read(query)
        recoveredCursor = true
      }
      if (generation !== this.readGeneration) return false
      response = confirmedAllianceView(response, query.type)
      let view =
        query.type === 'Directory'
          ? await this.ports.read({ type: 'Mine' })
          : response
      if (generation !== this.readGeneration) return false
      view = confirmedAllianceView(view, 'Mine')
      if (
        append &&
        !recoveredCursor &&
        previous &&
        view.alliance?.summary.id === previous.summary.id &&
        view.alliance.revision === previous.revision
      ) {
        const ids = new Set(previous.posts?.map((post) => post.id))
        view = {
          ...view,
          alliance: {
            ...view.alliance,
            posts: [
              ...(previous.posts ?? []),
              ...(view.alliance.posts ?? []).filter(
                (post) => !ids.has(post.id),
              ),
            ],
          },
        }
      }
      if (
        preserveBoard &&
        previous &&
        view.alliance?.summary.id === previous.summary.id &&
        view.alliance.revision === previous.revision &&
        (previous.posts?.length ?? 0) > (view.alliance.posts?.length ?? 0)
      ) {
        view = {
          ...view,
          alliance: {
            ...view.alliance,
            posts: previous.posts,
            next_post_before: previous.next_post_before,
          },
        }
      }
      if (
        previous &&
        (!view.alliance ||
          previous.summary.id !== view.alliance.summary.id ||
          previous.permissions.some(
            (permission) => !view.alliance!.permissions.includes(permission),
          ) ||
          previous.grantable_permissions.some(
            (permission) =>
              !view.alliance!.grantable_permissions.includes(permission),
          ))
      )
        this.ports.onAccessLost?.()
      const directoryResponse = query.type === 'Directory' ? response : null
      if (generation !== this.readGeneration) return false
      const directory = directoryResponse
        ? {
            directory: directoryResponse.directory,
            directory_count: directoryResponse.directory_count,
          }
        : null
      this.store.setState({
        view,
        directory,
        loading: false,
        refreshFailure: undefined,
        ...(background &&
          previousState.failure?.operation === query.type && {
            error: '',
            failure: undefined,
          }),
        ...(!background && {
          notice: recoveredCursor
            ? 'The noticeboard changed. Showing the newest notices.'
            : '',
        }),
      })
      return true
    } catch (error) {
      if (generation !== this.readGeneration) return false
      const lost = accessLost(error)
      if (
        previousView &&
        !lost &&
        (background || error instanceof MissingAllianceResponse)
      ) {
        this.store.setState({
          view: previousView,
          directory: previousState.directory,
          loading: false,
          refreshFailure: allianceFailure(query.type, error),
        })
        return false
      }
      if (lost) {
        this.commandGeneration++
        this.ports.onAccessLost?.()
      }
      this.store.setState({
        view: append && !lost ? previousView : null,
        directory: null,
        loading: false,
        error: errorMessage(error),
        failure: allianceFailure(query.type, error),
        refreshFailure: undefined,
        ...(lost ? { busy: false, pending: null, notice: '' } : {}),
      })
      return false
    }
  }
  async run(
    action: AllianceAction,
    expectedRevision?: number,
  ): Promise<boolean> {
    if (this.store.getState().busy || this.store.getState().pending)
      return false
    const revision = ['Create', 'Join', 'Apply', 'Withdraw'].includes(
      action.type,
    )
      ? null
      : (expectedRevision ??
        this.store.getState().view?.alliance?.revision ??
        null)
    const readGeneration = this.readGeneration
    const captured = structuredClone(action)
    const generation = this.commandGeneration
    let commandId: string
    const id = this.ports.newId()
    if (typeof id === 'string') commandId = id
    else {
      this.store.setState({ busy: true })
      try {
        commandId = await id
      } catch (error) {
        if (generation === this.commandGeneration) {
          const diagnostic = allianceFailure(captured.type, error)
          const failure = {
            ...diagnostic,
            application: reviewTarget(captured),
            condition: `Allocate command ID: ${diagnostic.condition}`,
            recoveryMessage: 'Your decision could not be sent. Try again.',
          }
          this.store.setState({
            busy: false,
            error: errorMessage(error),
            failure,
          })
        }
        return false
      }
      if (generation !== this.commandGeneration) return false
    }
    const pending = {
      command_id: commandId,
      expected_revision: revision,
      action: captured,
    }
    this.store.setState({ busy: false, pending })
    return this.submitPending(readGeneration)
  }
  retry(): Promise<boolean> {
    return this.submitPending(this.readGeneration)
  }
  private async submitPending(gestureRead: number): Promise<boolean> {
    const { pending, busy, view: previousView } = this.store.getState()
    if (!pending || busy) return false
    const generation = ++this.commandGeneration
    const newerRead = gestureRead !== this.readGeneration
    const readGeneration = this.readGeneration
    this.settling = pending
    const action = pending.action
    const application = reviewTarget(action)
    this.store.setState({
      busy: true,
      error: '',
      notice: '',
      ...(application &&
        this.store.getState().lastReviewFailure?.application ===
          application && { lastReviewFailure: undefined }),
    })
    try {
      const result = await this.ports.command(pending)
      if (generation !== this.commandGeneration) return false
      if (!result)
        throw new Error('Command status unknown. Retry to confirm the result.')
      if (['Leave', 'Disband', 'Transfer'].includes(pending.action.type))
        this.ports.onAccessLost?.()
      if (newerRead || readGeneration !== this.readGeneration) {
        this.store.setState({ busy: false, pending: null })
        await this.refresh()
        return true
      }
      const preserveBoard =
        !this.workspaceRefreshQueued &&
        [
          'SavePresentation',
          'CreatePost',
          'EditPost',
          'PinPost',
          'DeletePost',
        ].includes(pending.action.type)
      this.store.setState({
        busy: false,
        pending: null,
        view: preserveBoard ? previousView : null,
        directory: null,
      })
      await this.load(
        { type: 'Mine' },
        previousView?.alliance,
        preserveBoard ? 'preserve-board' : 'refresh',
      )
      return true
    } catch (error) {
      if (generation !== this.commandGeneration) return false
      const identityError = identityProblem(error)
      if (identityError) {
        const failure = {
          ...allianceFailure(action.type, error),
          application,
          recoveryMessage: identityError,
          condition: String((error as { code: string }).code),
        }
        if (futureCommand(error)) {
          this.store.setState({ busy: false, error: identityError, failure })
          return false
        }
        this.store.setState({ busy: false, pending: null })
        if (newerRead || readGeneration !== this.readGeneration)
          await this.refresh()
        else await this.load({ type: 'Mine' }, previousView?.alliance)
        if (generation === this.commandGeneration)
          this.store.setState({
            error: identityError,
            failure,
            ...(application && { lastReviewFailure: failure }),
          })
        return false
      }
      const status = statusCode(error)
      const rejected =
        status >= 400 && status < 500 && status !== 408 && status !== 429
      const message = `${errorMessage(error)}${status === 409 ? ' Refresh the alliance and submit again.' : ''}`
      const failure = { ...allianceFailure(action.type, error), application }
      if (rejected && application)
        this.store.setState({ lastReviewFailure: failure })
      const staleReview =
        status === 409 &&
        (pending.action.type === 'Accept' ||
          pending.action.type === 'Reject' ||
          warCommands.has(pending.action.type))
      if (newerRead || readGeneration !== this.readGeneration) {
        this.store.setState({
          busy: false,
          error: message,
          failure,
          ...(rejected ? { pending: null } : {}),
        })
        return false
      }
      if (
        status === 403 ||
        status === 404 ||
        staleReview ||
        (rejected && this.workspaceRefreshQueued)
      ) {
        // Missing targets and ordinary permission denials do not establish that
        // membership was lost. Hide the old view and recheck the actor's access.
        this.store.setState({
          busy: false,
          pending: null,
          view: null,
          directory: null,
        })
        if (await this.load({ type: 'Mine' }, previousView?.alliance))
          this.store.setState({ error: message, failure })
        return false
      }
      if (status === 409 && pending.action.type === 'SavePresentation') {
        this.store.setState({ busy: false, pending: null })
        await this.load(
          { type: 'Mine' },
          previousView?.alliance,
          'preserve-board',
        )
        this.store.setState({ error: message, failure })
        return false
      }
      if (accessLost(error)) this.ports.onAccessLost?.()
      this.store.setState({
        busy: false,
        error: message,
        failure,
        ...(rejected ? { pending: null } : {}),
        ...(accessLost(error) ? { view: null, directory: null } : {}),
      })
      return false
    } finally {
      if (this.settling === pending) {
        this.settling = null
        if (!this.store.getState().pending) this.workspaceRefreshQueued = false
      }
    }
  }
}
