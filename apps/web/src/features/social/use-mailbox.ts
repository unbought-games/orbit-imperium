import { useEffect, useMemo, useState } from 'react'
import { useStore } from 'zustand'
import { useGameScreen } from '../../shell/screen-context'
import { currentServerTime } from '../../client-model/game-projection'
import { reportQuery } from '../../client-model/report-query'
import { defaultReportOptions } from '../report-list-options'
import { triageReports } from '../report-triage'
import { useReports } from '../use-reports'
import { useReportPagination } from '../use-report-pagination'
import { watchIntelligenceScope } from '../command-hud/intelligence-refresh'
import type { MailScope } from './mail-folders'
import { useMailSession } from './social-session'
import { useInboxManagement } from './use-inbox-management'
import { mailItems, matchingMail, reportMailItems } from './mail-items'
import { mailKey } from './inbox-management'
import { mailCondition } from './mail-problem'

export function useMailbox(
  scope: MailScope,
  reportsAvailable: boolean,
  active: boolean,
) {
  const {
    reportOptions,
    inboxSearch: search,
    inboxFilter: filter,
    inboxLimit: limit,
  } = useMailSession()
  const { model, view } = useGameScreen()
  const archived = scope === 'Archived'
  const mailbox = useStore(model.store, (s) =>
    archived ? s.archivedMailbox : s.mailbox,
  )
  const inbox = useStore(model.store, (s) => s.mailbox)
  const specific = scope === 'Reports'
  const sortAvailable =
    reportsAvailable && (scope === 'Inbox' || specific || archived)
  const options = useMemo(
    () =>
      specific
        ? reportOptions
        : {
            ...defaultReportOptions,
            sort: sortAvailable ? reportOptions.sort : ('newest' as const),
          },
    [specific, reportOptions, sortAvailable],
  )
  const context = JSON.stringify([active, scope, search, filter, options])
  const management = useInboxManagement(model, context)

  const showReports = active && sortAvailable
  const showSocial = active && scope !== 'Reports'
  const now = useStore(model.store, currentServerTime)
  const [attempt, setAttempt] = useState(0)
  const [mailError, setMailError] = useState('')
  useEffect(() => {
    if (!showSocial) return
    let active = true
    setMailError('')
    const load = () =>
      void model
        .refreshMailbox(archived)
        .then(() => {
          if (active) setMailError('')
        })
        .catch((error: unknown) => {
          if (active) setMailError(mailCondition(error))
        })
    load()
    const stop = archived
      ? watchIntelligenceScope(model.store, load)
      : undefined
    return () => {
      stop?.()
      active = false
    }
  }, [model, attempt, showSocial, archived])
  const query = reportQuery(options, archived)
  if (filter === 'unread') query.filter.unread_only = true
  const reports = useReports(
    model,
    null,
    query,
    !showReports || management.busy,
  )
  const rows = useMemo(() => {
    const headers = showReports ? (reports.page?.items ?? []) : []
    const items = specific
      ? reportMailItems(
          triageReports(
            headers,
            options.sort,
            false,
            options.status,
            false,
            'inbox',
            options.kind,
          ),
          view.binding.player,
          reports.page?.player_names,
        )
      : mailItems(
          mailbox,
          headers,
          view.binding.player,
          reports.page?.player_names,
          archived,
          options.sort,
        )
    return matchingMail(items, search, filter === 'unread', scope)
  }, [
    archived,
    specific,
    options,
    mailbox,
    reports.page,
    showReports,
    scope,
    view.binding.player,
    search,
    filter,
  ])
  const shown = rows.slice(0, limit)
  const chosen = rows.filter((item) => management.selected.has(mailKey(item)))
  const sentinel = useReportPagination(
    specific &&
      active &&
      !management.editing &&
      !management.busy &&
      !reports.loading &&
      !reports.loadingMore &&
      !reports.error &&
      !reports.changingVisibility &&
      rows.length <= limit,
    reports.page?.next_cursor,
    reports.more,
  )
  const ready = (!showSocial || !!mailbox) && (!showReports || !!reports.page)
  const failed = (showSocial && !!mailError) || (showReports && !!reports.error)
  const [selectRequest, setSelectRequest] = useState<string | null>(null)
  const selectingAll = management.editing && selectRequest === context
  const moreReports = showReports && !!reports.page?.has_more
  const complete = ready && !failed && !moreReports
  const { selectAll } = management
  useEffect(() => {
    if (selectRequest === null) return
    if (!selectingAll || !active || failed) {
      setSelectRequest(null)
    } else if (complete) {
      selectAll(rows, true)
      setSelectRequest(null)
    } else if (moreReports && reports.canLoadMore) {
      reports.more()
    }
  }, [
    selectRequest,
    selectingAll,
    active,
    failed,
    complete,
    selectAll,
    rows,
    moreReports,
    reports,
  ])

  return {
    archived,
    inbox,
    specific,
    options,
    management,
    showReports,
    showSocial,
    now,
    mailError,
    reports,
    rows,
    shown,
    chosen,
    sentinel,
    ready,
    failed,
    selectingAll,
    complete,
    selectAllMatching: () =>
      complete ? management.selectAll(rows) : setSelectRequest(context),
    retryMail: () => setAttempt((n) => n + 1),
  }
}
