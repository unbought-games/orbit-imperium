import {
  Archive,
  Check,
  ListChecks,
  MailCheck,
  Pencil,
  Inbox,
} from 'lucide-react'
import { useState, useCallback, useEffect, type RefObject } from 'react'
import { Button } from '../../ui/button'
import { ErrorBannerSlot } from '../../ui/error-banner'
import { Field, Input, Select } from '../../ui/form'
import { useGameScreen } from '../../shell/screen-context'
import { reportQuery } from '../../client-model/report-query'
import { defaultReportOptions } from '../report-list-options'
import { useReportAgePreference } from '../report-age-preference'
import { ageCutoff } from '../report-triage'
import { useReports } from '../use-reports'
import { ReportControlPanel } from '../report-filters'
import { useReportArchiveShortcut } from '../use-report-archive-shortcut'
import { mailItems, type MailItem } from './mail-items'
import { canArchive, type InboxWork } from './inbox-management'
import type { SocialMailbox } from '../../client-model/social-mailbox'
import { MailProblem, mailCondition } from './mail-problem'
import styles from './mailbox.module.css'
import controls from '../report-controls.module.css'

export function InboxEdit({
  editing,
  toggle,
  disabled,
}: {
  editing: boolean
  toggle: () => void
  disabled: boolean
}) {
  return (
    <Button
      variant={editing ? 'secondary' : 'ghost'}
      size="compact"
      aria-label={editing ? 'Done editing' : 'Edit inbox'}
      title={editing ? 'Done editing' : 'Edit inbox'}
      aria-pressed={editing}
      disabled={disabled}
      onClick={toggle}
    >
      {editing ? <Check size={16} /> : <Pencil size={16} />}
      <span className={styles.editLabel}>{editing ? 'Done' : 'Edit'}</span>
    </Button>
  )
}

export function InboxSelection({
  items,
  complete = true,
  chosen,
  archived,
  busy,
  selectAll,
  done,
  selectAllRef,
  run,
}: {
  items: MailItem[]
  complete?: boolean
  chosen: MailItem[]
  archived: boolean
  busy: boolean
  selectAllRef?: RefObject<HTMLButtonElement | null>
  done?: () => void
  selectAll: () => void
  run: (rows: MailItem[], action: InboxWork['action']) => void
}) {
  const archiveButton = useReportArchiveShortcut(!archived)
  const all = complete && items.length > 0 && chosen.length === items.length
  return (
    <div
      role="group"
      aria-label="Inbox selection"
      className={styles.selectionBar}
    >
      <Button
        variant="ghost"
        size="compact"
        ref={selectAllRef}
        aria-pressed={all}
        disabled={busy || (complete && !items.length)}
        onClick={selectAll}
        title="Select all matching items"
      >
        <ListChecks size={16} />
        <span className={done ? styles.srOnly : undefined}>
          {all ? 'Clear selection' : 'Select all'}
        </span>
      </Button>
      <span aria-live="polite">{chosen.length} selected</span>
      {(!done || chosen.length > 0) && (
        <Button
          size={done ? 'icon-large' : 'compact'}
          variant={done ? 'ghost' : 'secondary'}
          disabled={busy || !chosen.some((row) => row.unread)}
          onClick={() => run(chosen, 'read')}
        >
          <MailCheck size={16} />
          <span className={done ? styles.srOnly : undefined}>Mark as read</span>
        </Button>
      )}
      {(!done || chosen.length > 0) && (
        <Button
          size={done ? 'icon-large' : 'compact'}
          variant={done ? 'ghost' : 'secondary'}
          ref={archiveButton}
          aria-keyshortcuts={archived ? undefined : 'e'}
          disabled={busy || !chosen.some(canArchive)}
          onClick={() => run(chosen, archived ? 'restore' : 'archive')}
        >
          {archived ? <Inbox size={16} /> : <Archive size={16} />}{' '}
          <span className={done ? styles.srOnly : undefined}>
            {archived ? 'Move to inbox' : 'Archive'}
          </span>
        </Button>
      )}
      {done && (
        <Button
          variant="ghost"
          size="small"
          aria-label="Done editing"
          onClick={done}
          disabled={busy}
        >
          Done
        </Button>
      )}
    </div>
  )
}

export function ArchiveAll({
  anchor,
  open,
  setOpen,
  mailbox,
  reportsAvailable,
  now,
  busy,
  run,
}: {
  anchor: RefObject<HTMLButtonElement | null>
  open: boolean
  setOpen: (value: boolean) => void
  mailbox: SocialMailbox | null
  reportsAvailable: boolean
  now: number
  busy: boolean
  run: (rows: MailItem[], action: InboxWork['action']) => void
}) {
  const { model, view } = useGameScreen()
  const [age, setAge] = useReportAgePreference()
  const reports = useReports(
    model,
    null,
    reportQuery(defaultReportOptions, false),
    !open || busy || !reportsAvailable,
    true,
  )
  const [socialReady, setSocialReady] = useState(false)
  const [error, setError] = useState('')
  const load = useCallback(async () => {
    setSocialReady(false)
    setError('')
    try {
      await model.refreshMailbox()
      setSocialReady(true)
    } catch (e) {
      setError(mailCondition(e))
    }
  }, [model])
  useEffect(() => {
    if (open) void load()
  }, [open, load])
  const complete =
    socialReady &&
    !!mailbox &&
    (!reportsAvailable ||
      (!!reports.page &&
        !reports.page.has_more &&
        !reports.loading &&
        !reports.loadingMore &&
        !reports.error))
  const eligible = open
    ? mailItems(
        mailbox,
        reportsAvailable ? (reports.page?.items ?? []) : [],
        view.binding.player,
      ).filter(canArchive)
    : []
  const cutoff = ageCutoff(
    age.preset === 'custom' ? age.customHours : age.preset,
    now,
  )
  const old = cutoff === null ? [] : eligible.filter((item) => item.at < cutoff)
  const archive = (rows: MailItem[]) => {
    setOpen(false)
    run(rows, 'archive')
  }
  return (
    <>
      <ReportControlPanel
        title="Archive inbox items"
        open={open}
        onClose={() => setOpen(false)}
        anchor={anchor}
      >
        <div className={controls.fields}>
          {open && <ErrorBannerSlot model={model} surface="dialog" />}
          <p className={controls.scope}>
            Applies to the entire inbox.{' '}
            {mailbox?.applicationNotices?.length
              ? 'Starred reports and pending applications stay.'
              : 'Starred reports stay.'}
          </p>
          <Field>
            Older than
            <Select
              value={age.preset}
              onChange={(e) => setAge({ ...age, preset: e.target.value })}
            >
              <option value="24">24 hours</option>
              <option value="168">7 days</option>
              <option value="720">30 days</option>
              <option value="custom">Custom</option>
            </Select>
          </Field>
          {age.preset === 'custom' && (
            <Field>
              Hours
              <Input
                type="number"
                min="0.01"
                step="any"
                value={age.customHours}
                onChange={(e) =>
                  setAge({ ...age, customHours: e.target.value })
                }
              />
            </Field>
          )}
          {error && (
            <MailProblem
              message="Your messages couldn’t load. Try again."
              site="MAIL-ARCHIVE-ALL-SOCIAL"
              operation="Load all inbox messages"
              condition={error}
              retry={() => void load()}
            />
          )}
          {reportsAvailable && reports.error != null && (
            <MailProblem
              message="Your reports couldn’t load. Try again."
              site="MAIL-ARCHIVE-ALL-REPORTS"
              operation="Load all inbox reports"
              condition={mailCondition(reports.error)}
              retry={reports.retry}
            />
          )}
          <Button
            variant="secondary"
            disabled={!complete || !old.length || busy}
            onClick={() => archive(old)}
          >
            {complete ? 'Archive older (' + old.length + ')' : 'Archive older'}
          </Button>
          <Button
            disabled={!complete || !eligible.length || busy}
            onClick={() => archive(eligible)}
          >
            {complete
              ? 'Archive all (' + eligible.length + ')'
              : 'Loading inbox…'}
          </Button>
        </div>
      </ReportControlPanel>
    </>
  )
}
