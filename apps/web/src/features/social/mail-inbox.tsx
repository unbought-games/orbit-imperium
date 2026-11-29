import { useMailSession } from './social-session'
import { MailRow } from './mail-row'
import type { MailScope } from './mail-folders'
import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { useStore } from 'zustand'
import { Inbox } from 'lucide-react'
import { reportQuery } from '../../client-model/report-query'
import { currentServerTime } from '../../client-model/game-projection'
import { useGameScreen } from '../../shell/screen-context'
import { Button } from '../../ui/button'
import { EmptyState } from '../../ui/empty-state'
import { LoadingRegion } from '../../ui/loading-region'
import { defaultReportOptions } from '../report-list-options'
import { useReports } from '../use-reports'
import { mailItems, matchingMail } from './mail-items'
import { markInboxRead, inboxReadTargets } from './mark-inbox-read'
import { MailProblem, mailCondition } from './mail-problem'
import styles from './mailbox.module.css'

export function Mailbox({
  scope,
  reportsAvailable,
  active,
  renderHeader,
  children,
}: {
  scope: MailScope
  reportsAvailable: boolean
  active: boolean
  renderHeader: (mark: (() => void) | undefined, canMark: boolean) => ReactNode
  children: ReactNode
}) {
  const {
    inboxSearch: search,
    setInboxSearch: setSearch,
    inboxFilter: filter,
    setInboxFilter: setFilter,
    inboxLimit: limit,
    setInboxLimit: setLimit,
  } = useMailSession()
  const { model, view } = useGameScreen()
  const mailbox = useStore(model.store, (s) => s.mailbox)
  const showReports =
    active && reportsAvailable && (scope === 'Inbox' || scope === 'Reports')
  const showSocial = active && scope !== 'Reports'
  const now = useStore(model.store, currentServerTime)
  const [marking, setMarking] = useState(false)
  const [readError, setReadError] = useState<{
    condition: string
    targets: ReturnType<typeof inboxReadTargets>
  } | null>(null)

  const [attempt, setAttempt] = useState(0)
  const [mailError, setMailError] = useState('')
  useEffect(() => {
    if (!showSocial) return
    let active = true
    setMailError('')
    void model.refreshMailbox().catch((error: unknown) => {
      if (active) setMailError(mailCondition(error))
    })
    return () => {
      active = false
    }
  }, [model, attempt, showSocial])
  const reports = useReports(
    model,
    null,
    reportQuery({ ...defaultReportOptions, status: filter }, false),
    !showReports,
  )
  const rows = useMemo(
    () =>
      matchingMail(
        mailItems(
          mailbox,
          showReports ? (reports.page?.items ?? []) : [],
          view.binding.player,
          reports.page?.player_names,
        ),
        search,
        filter === 'unread',
        scope,
      ),
    [
      mailbox,
      reports.page,
      showReports,
      scope,
      view.binding.player,
      search,
      filter,
    ],
  )
  const shown = rows.slice(0, limit)
  const mark = async (targets = inboxReadTargets(shown)) => {
    if (marking) return
    setMarking(true)
    setReadError(null)
    try {
      await markInboxRead(model, targets)
    } catch (error) {
      setReadError({ condition: mailCondition(error), targets })
    } finally {
      setMarking(false)
    }
  }
  const ready = (!showSocial || !!mailbox) && (!showReports || !!reports.page)
  const failed = (showSocial && !!mailError) || (showReports && !!reports.error)
  const category =
    scope === 'Alliance' ? 'alliance messages' : scope.toLowerCase()
  const emptyTitle =
    scope === 'Inbox' ? 'Your inbox is empty' : `No ${category} yet`
  const emptyDescription = {
    Inbox:
      'Direct messages, alliance messages, and mission reports appear here.',
    Conversations: 'Compose a message to start a conversation.',
    Reports: 'Your fleet and mission reports will appear here.',
    Alliance: 'Alliance circulars and applications you can review appear here.',
  }[scope]
  const filtered = !!search.trim() || filter === 'unread'
  const clear = () => {
    setSearch('')
    setFilter('all')
  }
  return (
    <>
      {renderHeader(
        active ? () => void mark() : undefined,
        active && !marking && shown.some((row) => row.unread),
      )}
      {!active ? (
        children
      ) : (
        <section className={styles.inbox} aria-label="Combined inbox">
          {readError && (
            <MailProblem
              message="Some items couldn’t be marked as read. Try again to finish."
              site="MAIL-INBOX-READ"
              operation="Mark shown inbox items as read"
              condition={readError.condition}
              retry={() => void mark(readError.targets)}
            />
          )}
          {showSocial && mailError && (
            <MailProblem
              message="Your messages couldn’t load. Try again."
              site="MAIL-INBOX-SOCIAL"
              operation="Read conversations and alliance messages"
              condition={mailError}
              retry={() => setAttempt((n) => n + 1)}
            />
          )}
          {showReports && reports.error != null && (
            <MailProblem
              message="Your reports couldn’t load. Try again."
              site="MAIL-INBOX-REPORTS"
              operation="Read the report inbox"
              condition={mailCondition(reports.error)}
              retry={reports.retry}
            />
          )}
          <LoadingRegion
            loading={!rows.length && !ready && !failed}
            label="Loading your inbox"
          >
            {!!rows.length && (
              <div className={styles.list}>
                {shown.map((item) => (
                  <MailRow
                    key={item.kind + item.id}
                    item={item}
                    scope={scope}
                    now={now}
                  />
                ))}
              </div>
            )}
            {ready && !rows.length && !failed && (
              <EmptyState
                icon={Inbox}
                title={
                  search.trim()
                    ? 'No matching messages'
                    : filter === 'unread'
                      ? 'No unread ' +
                        (scope === 'Inbox' ? 'messages' : category)
                      : emptyTitle
                }
                description={
                  filtered
                    ? search.trim()
                      ? 'Try another search or clear your filters.'
                      : 'You’ve read every item in this view.'
                    : emptyDescription
                }
                actions={
                  filtered ? (
                    <Button variant="secondary" onClick={clear}>
                      Clear filters
                    </Button>
                  ) : undefined
                }
              />
            )}
          </LoadingRegion>
          {shown.length > 0 && !ready && !failed && (
            <p className={styles.footer} role="status">
              {showReports && !reports.page
                ? 'Loading reports…'
                : 'Loading messages…'}
            </p>
          )}
          {rows.length > limit && (
            <Button variant="secondary" onClick={() => setLimit(limit + 50)}>
              Show more items
            </Button>
          )}
          {showReports && reports.page?.has_more && (
            <div className={styles.footer}>
              <Button
                variant="secondary"
                size="small"
                disabled={reports.loadingMore || reports.changingVisibility}
                onClick={reports.more}
              >
                {reports.loadingMore ? 'Loading reports…' : 'Load more reports'}
              </Button>
              {search.trim() && <span>Search includes loaded reports.</span>}
            </div>
          )}
        </section>
      )}
    </>
  )
}
