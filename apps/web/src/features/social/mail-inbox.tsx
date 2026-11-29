import { useMailbox } from './use-mailbox'
import { useMailSession } from './social-session'
import { MailRow } from './mail-row'
import type { MailScope } from './mail-folders'
import { type ReactNode } from 'react'
import { useStore } from 'zustand'
import { Inbox } from 'lucide-react'
import { useShallow } from 'zustand/react/shallow'
import {
  outboundFleetTargets,
  reportHasOutboundFleet,
} from '../report-outbound-fleets'
import { ReportListRow } from '../report-list-row'
import { useGameScreen } from '../../shell/screen-context'
import { Button } from '../../ui/button'
import { EmptyState } from '../../ui/empty-state'
import { LoadingRegion } from '../../ui/loading-region'
import { defaultReportOptions, reportSortOptions } from '../report-list-options'
import { InboxEdit, InboxSelection, ArchiveAll } from './inbox-actions'
import { mailKey } from './inbox-management'
import { ReportFilters } from '../report-filters'
import { reportKindLabel } from '../report-preview'
import { X, MailCheck, ArrowDownWideNarrow } from 'lucide-react'
import { MailProblem, mailCondition } from './mail-problem'
import styles from './mailbox.module.css'

export function Mailbox({
  scope,
  reportsAvailable,
  active,
  renderHeader,
  onOpenReport,
  children,
}: {
  scope: MailScope
  reportsAvailable: boolean
  active: boolean
  onOpenReport: () => void
  renderHeader: (actions: ReactNode) => ReactNode
  children: ReactNode
}) {
  const { model, body, route, universeName } = useGameScreen()
  const {
    reportOptions,
    inboxSearch: search,
    inboxFilter: filter,
    inboxLimit: limit,
    setInboxLimit: setLimit,
    setInboxSearch: setSearch,
    setInboxFilter: setFilter,
    setReportOptions,
  } = useMailSession()
  const outboundTargets = useStore(
    model.store,
    useShallow(outboundFleetTargets),
  )
  const {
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
    selectAllMatching,
    retryMail,
  } = useMailbox(scope, reportsAvailable, active)
  const category =
    scope === 'Alliance' ? 'alliance messages' : scope.toLowerCase()
  const emptyTitle = archived
    ? 'Your archive is empty'
    : scope === 'Inbox'
      ? 'Your inbox is empty'
      : `No ${category} yet`
  const emptyDescription = {
    Inbox:
      'Direct messages, alliance messages, and mission reports appear here.',
    Archived:
      'Items you archive appear here. Select items to move them back to your inbox.',
    Conversations: 'Compose a message to start a conversation.',
    Reports: 'Your fleet and mission reports will appear here.',
    Alliance: 'Alliance circulars and applications you can review appear here.',
  }[scope]
  const filtered =
    !!search.trim() ||
    filter === 'unread' ||
    options.kind !== 'all' ||
    options.status !== 'all'
  const clear = () => {
    setSearch('')
    setFilter('all')
    if (specific)
      setReportOptions({ ...defaultReportOptions, sort: reportOptions.sort })
  }
  return (
    <>
      {renderHeader(
        active && (
          <>
            {!management.editing && (
              <Button
                variant="ghost"
                size="compact"
                aria-label="Mark shown as read"
                title="Mark shown as read"
                disabled={management.busy || !shown.some((row) => row.unread)}
                onClick={() => management.run(shown, 'read')}
              >
                <MailCheck size={16} />
                <span className={styles.editLabel}>Mark shown as read</span>
              </Button>
            )}
            {!archived && (
              <ArchiveAll
                mailbox={inbox}
                now={now}
                reportsAvailable={reportsAvailable}
                busy={management.blocked}
                run={management.run}
              />
            )}
            <InboxEdit
              editing={management.editing}
              toggle={management.toggleEdit}
              disabled={management.busy}
            />
          </>
        ),
      )}
      {!active ? (
        children
      ) : (
        <section className={styles.inbox} aria-label="Combined inbox">
          {showReports && (
            <div className={styles.sortBar}>
              <div
                role="group"
                aria-label="Sort inbox"
                className={styles.sortChoices}
              >
                <ArrowDownWideNarrow size={16} aria-hidden="true" />
                {reportSortOptions.map(({ value, label, short }) => (
                  <Button
                    key={value}
                    variant="ghost"
                    size="inline"
                    aria-label={label}
                    title={label}
                    aria-pressed={options.sort === value}
                    disabled={management.busy || selectingAll}
                    onClick={() =>
                      setReportOptions({ ...reportOptions, sort: value })
                    }
                  >
                    <span className={styles.fullScope}>{label}</span>
                    <span className={styles.shortScope}>{short}</span>
                  </Button>
                ))}
              </div>
              {specific && (
                <ReportFilters
                  options={options}
                  change={setReportOptions}
                  disabled={management.busy || selectingAll}
                />
              )}
            </div>
          )}
          {specific && (options.kind !== 'all' || options.status !== 'all') && (
            <div className={styles.reportTools}>
              {options.kind !== 'all' && (
                <Button
                  size="compact"
                  variant="ghost"
                  aria-label={
                    'Remove ' + reportKindLabel(options.kind) + ' filter'
                  }
                  onClick={() => setReportOptions({ ...options, kind: 'all' })}
                >
                  {reportKindLabel(options.kind)}
                  <X size={16} />
                </Button>
              )}
              {options.status !== 'all' && (
                <Button
                  size="compact"
                  variant="ghost"
                  aria-label={'Remove ' + options.status + ' filter'}
                  onClick={() =>
                    setReportOptions({ ...options, status: 'all' })
                  }
                >
                  {options.status}
                  <X size={16} />
                </Button>
              )}
            </div>
          )}
          {management.editing && (
            <InboxSelection
              items={rows}
              complete={complete}
              chosen={chosen}
              archived={archived}
              busy={management.blocked || selectingAll}
              selectAll={selectAllMatching}
              run={management.run}
            />
          )}
          {selectingAll && (
            <p role="status" className={styles.footer}>
              Selecting all matching items…
            </p>
          )}
          {management.busy && (
            <p className={styles.footer} role="status">
              Updating inbox…
            </p>
          )}
          {management.failure && (
            <MailProblem
              message={
                management.failure.cooldown
                  ? 'Cooldown over. Retry the remaining selected items when you’re ready.'
                  : management.failure.work.action === 'read'
                    ? 'Some items couldn’t be marked as read. Try again to finish.'
                    : 'Some items couldn’t be moved. Try again to finish.'
              }
              site={
                'MAIL-INBOX-' + management.failure.work.action.toUpperCase()
              }
              operation={
                'Apply inbox ' +
                management.failure.work.action +
                ' to the selected items'
              }
              condition={management.failure.condition}
              retry={management.retry}
            />
          )}
          {showSocial && mailError && (
            <MailProblem
              message="Your messages couldn’t load. Try again."
              site="MAIL-INBOX-SOCIAL"
              operation="Read conversations and alliance messages"
              condition={mailError}
              retry={retryMail}
            />
          )}
          {showReports && reports.error != null && (
            <MailProblem
              message="Your reports couldn’t load. Try again."
              site="MAIL-INBOX-REPORTS"
              label="Retry reports"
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
                {shown.map((item) =>
                  item.kind === 'report' &&
                  (scope === 'Reports' || scope === 'Archived') &&
                  body &&
                  !management.editing ? (
                    <ReportListRow
                      key={mailKey(item)}
                      report={item.header}
                      model={model}
                      playerNames={reports.page?.player_names}
                      now={now}
                      universe={universeName}
                      origin={body.id}
                      disabled={management.busy}
                      onOpen={onOpenReport}
                      fleetEnRoute={reportHasOutboundFleet(
                        item.header.preview,
                        outboundTargets,
                      )}
                      inboxTarget={
                        route.page === 'reports'
                          ? undefined
                          : { report: item.id, folder: scope }
                      }
                      subject={item.header.preview ? item.title : undefined}
                    />
                  ) : (
                    <MailRow
                      key={mailKey(item)}
                      onOpenReport={onOpenReport}
                      selection={
                        management.editing
                          ? {
                              checked: management.selected.has(mailKey(item)),
                              disabled: management.blocked || selectingAll,
                              toggle: (shift) =>
                                management.toggle(item, shown, shift),
                            }
                          : undefined
                      }
                      item={item}
                      scope={scope}
                      now={now}
                    />
                  ),
                )}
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
            <div className={styles.footer} ref={sentinel}>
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
