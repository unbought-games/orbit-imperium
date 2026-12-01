import { Menu } from '@base-ui/react/menu'
import { Check, ChevronDown, Search } from 'lucide-react'
import { useRef, useState } from 'react'
import { useStore } from 'zustand'
import { useShallow } from 'zustand/react/shallow'
import { mailScopeUnreadCounts } from '../../client-model/inbox-unread'
import { useGameScreen } from '../../shell/screen-context'
import { ActionSheet } from '../../ui/action-sheet'
import { Button } from '../../ui/button'
import { Field, Input, Select } from '../../ui/form'
import {
  defaultReportOptions,
  reportSortOptions,
  reportTypes,
  type ReportListOptions,
} from '../report-list-options'
import { reportKindLabel } from '../report-preview'
import { isMailScope, mailScopes, type MailFolder } from './mail-folders'
import { useMailSession } from './social-session'
import styles from './mailbox.module.css'
import menu from './social-menu.module.css'

const folderTitle = (folder: MailFolder) =>
  folder === 'Blocks' ? 'Blocked players' : folder

function useInboxCriteria(folder: MailFolder, reports: boolean) {
  const { inboxSearch, inboxFilter, reportOptions } = useMailSession()
  const specific = folder === 'Reports'
  const sortable =
    reports && (specific || folder === 'Archived' || folder === 'Inbox')
  const status =
    inboxFilter === 'unread'
      ? 'unread'
      : specific
        ? reportOptions.status
        : 'all'
  const summary = [
    inboxSearch.trim() && '“' + inboxSearch.trim() + '”',
    status === 'unread' && 'Unread',
    status === 'starred' && 'Starred',
    specific &&
      reportOptions.kind !== 'all' &&
      reportKindLabel(reportOptions.kind),
    sortable &&
      reportOptions.sort !== 'newest' &&
      reportSortOptions.find((o) => o.value === reportOptions.sort)?.label,
  ]
    .filter(Boolean)
    .join(' · ')
  return { specific, sortable, status, summary }
}

export function MobileMailboxFolders({
  folder,
  reports,
  change,
}: {
  folder: MailFolder
  reports: boolean
  change: (folder: MailFolder) => void
}) {
  const { model } = useGameScreen()
  const counts = useStore(
    model.store,
    useShallow((s) => mailScopeUnreadCounts(s, reports)),
  )
  const count =
    isMailScope(folder) && folder !== 'Archived' ? counts[folder] : null
  const { summary } = useInboxCriteria(folder, reports)
  return (
    <Menu.Root>
      <div className={styles.folderHeading}>
        <h2 className={styles.mobileTitle}>
          <Menu.Trigger
            className={styles.folderTrigger}
            aria-label={'Choose folder, ' + folderTitle(folder)}
            aria-description={count == null ? undefined : count + ' unread'}
          >
            <span>{folderTitle(folder)}</span>
            {!!count && (
              <span
                className={styles.titleCount}
                aria-label={count + ' unread'}
              >
                {count === 99 ? '99+' : count}
              </span>
            )}
            <ChevronDown size={16} aria-hidden="true" />
          </Menu.Trigger>
        </h2>
        {isMailScope(folder) && summary && (
          <small className={styles.criteria} title={summary}>
            {summary}
          </small>
        )}
      </div>
      <Menu.Portal>
        <Menu.Positioner
          align="start"
          collisionPadding={8}
          className={menu.positioner}
        >
          <Menu.Popup className={menu.menu} aria-label="Mailbox folders">
            <Menu.RadioGroup
              value={folder}
              onValueChange={(value) => change(value as MailFolder)}
            >
              {mailScopes
                .filter((scope) => scope !== 'Reports' || reports)
                .map((scope) => (
                  <Menu.RadioItem
                    key={scope}
                    aria-label={scope === 'Inbox' ? 'All types' : scope}
                    value={scope}
                    closeOnClick
                    className={menu.menuItem}
                  >
                    {scope === 'Inbox' ? 'All types' : scope}
                    {scope !== 'Archived' && !!counts[scope] && (
                      <span className={styles.folderCount}>
                        {counts[scope] === 99 ? '99+' : counts[scope]} unread
                      </span>
                    )}
                    <Menu.RadioItemIndicator>
                      <Check size={16} />
                    </Menu.RadioItemIndicator>
                  </Menu.RadioItem>
                ))}
              <Menu.Separator className={menu.separator} />
              <Menu.Group>
                <Menu.GroupLabel className={styles.menuLabel}>
                  Contacts
                </Menu.GroupLabel>
                {(['Friends', 'Requests', 'Blocks'] as const).map((name) => (
                  <Menu.RadioItem
                    key={name}
                    value={name}
                    closeOnClick
                    className={menu.menuItem}
                  >
                    {folderTitle(name)}
                    <Menu.RadioItemIndicator>
                      <Check size={16} />
                    </Menu.RadioItemIndicator>
                  </Menu.RadioItem>
                ))}
              </Menu.Group>
            </Menu.RadioGroup>
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  )
}

export function MobileInboxSearch({
  folder,
  reports,
  change,
  disabled,
}: {
  folder: MailFolder
  reports: boolean
  change: (folder: MailFolder) => void
  disabled: boolean
}) {
  const {
    inboxSearch,
    setInboxSearch,
    setInboxFilter,
    reportOptions,
    setReportOptions,
  } = useMailSession()
  const [open, setOpen] = useState(false)
  const anchor = useRef<HTMLButtonElement>(null)
  const { specific, sortable, status, summary } = useInboxCriteria(
    folder,
    reports,
  )
  const active = !!summary
  const title = 'Search and filter'
  return (
    <>
      <Button
        ref={anchor}
        variant="ghost"
        size="icon-large"
        aria-label={title}
        title={title}
        aria-description={summary || undefined}
        aria-haspopup="dialog"
        aria-expanded={open}
        data-filter-active={active}
        className={styles.searchTrigger}
        disabled={disabled}
        onClick={() => setOpen(true)}
      >
        <Search size={16} />
        {active && (
          <span className={styles.filterDot} aria-label="Filters active" />
        )}
      </Button>
      <ActionSheet
        open={open}
        onOpenChange={setOpen}
        title={title}
        returnFocusRef={anchor}
        initialSnap={75}
        snapPoints={[50, 75, 95]}
      >
        <div className={styles.searchFields}>
          <Field>
            Search inbox
            <Input
              type="search"
              placeholder="Player, target, or message"
              value={inboxSearch}
              onChange={(e) => setInboxSearch(e.target.value)}
            />
          </Field>
          <Field>
            Status
            <Select
              value={status}
              onChange={(e) => {
                const value = e.target.value as ReportListOptions['status']
                setInboxFilter(value === 'unread' ? 'unread' : 'all')
                if (specific)
                  setReportOptions({
                    ...reportOptions,
                    status: value === 'starred' ? value : 'all',
                  })
              }}
            >
              <option value="all">All messages</option>
              <option value="unread">Unread</option>
              {specific && <option value="starred">Starred</option>}
            </Select>
          </Field>
          {reports && (specific || folder === 'Inbox') && (
            <Field>
              Report type
              <Select
                value={specific ? reportOptions.kind : 'all'}
                onChange={(e) => {
                  setReportOptions({
                    ...reportOptions,
                    status: specific ? reportOptions.status : 'all',
                    kind: e.target.value,
                  })
                  if (!specific) change('Reports')
                }}
              >
                <option value="all">All types</option>
                {reportTypes.map((kind) => (
                  <option key={kind} value={kind}>
                    {reportKindLabel(kind)}
                  </option>
                ))}
              </Select>
            </Field>
          )}
          {sortable && (
            <Field>
              Sort by
              <Select
                value={reportOptions.sort}
                onChange={(e) =>
                  setReportOptions({
                    ...reportOptions,
                    sort: e.target.value as ReportListOptions['sort'],
                  })
                }
              >
                {reportSortOptions.map((option) => (
                  <option key={option.value} value={option.value}>
                    {option.label}
                  </option>
                ))}
              </Select>
            </Field>
          )}
          <div className={styles.searchFooter}>
            <Button
              variant="ghost"
              disabled={!active}
              onClick={() => {
                setInboxSearch('')
                setInboxFilter('all')
                setReportOptions(defaultReportOptions)
              }}
            >
              Reset
            </Button>
            <Button onClick={() => setOpen(false)}>Show results</Button>
          </div>
        </div>
      </ActionSheet>
    </>
  )
}
