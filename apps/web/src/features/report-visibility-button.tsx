import { ReportActionLabel } from './report-reader-actions'
import styles from './reports.module.css'
import { Archive, Inbox } from 'lucide-react'
import type { Coordinator } from '../client-model/coordinator'
import { Button } from '../ui/button'
import { useStore } from 'zustand'
import { projectedReportHeader } from '../client-model/report-state'
import { useReportVisibility } from './use-report-visibility'
import { useReportArchiveShortcut } from './use-report-archive-shortcut'

export function ReportVisibilityButton({
  model,
  report,
  hidden,
  disabled,
  compact = false,
  onCommitted,
  detail,
}: {
  model: Coordinator
  report: string
  hidden: boolean
  disabled: boolean
  compact?: boolean
  onCommitted?: (hidden: boolean) => void
  detail?: boolean
}) {
  const archiveButton = useReportArchiveShortcut(!!detail && !hidden)
  const visibility = useReportVisibility(model, report, onCommitted)
  const starred = useStore(
    model.store,
    (s) =>
      projectedReportHeader(s.reportHeaders, s.attempts.values(), report)
        ?.starred,
  )

  return (
    <div className={compact ? styles.compactVisibility : undefined}>
      <Button
        ref={detail && !hidden ? archiveButton : undefined}
        variant={compact ? 'ghost' : 'secondary'}
        size={detail ? 'icon-large' : compact ? 'icon-touch' : undefined}
        aria-label={hidden ? 'Move to inbox' : 'Archive report'}
        aria-keyshortcuts={hidden ? undefined : 'e'}
        disabled={
          disabled || visibility.disabled || (!detail && !hidden && !!starred)
        }
        title={
          !detail && starred && !hidden
            ? 'Open this report and unstar it before archiving'
            : hidden
              ? 'Move to inbox'
              : 'Archive report (E)'
        }
        onClick={() => {
          void visibility.change(!hidden, detail && !hidden)
        }}
      >
        {compact ? (
          hidden ? (
            <Inbox size={16} aria-hidden="true" />
          ) : (
            <Archive size={16} aria-hidden="true" />
          )
        ) : hidden ? (
          'Move to inbox'
        ) : (
          'Archive report'
        )}
        {detail && compact && (
          <ReportActionLabel>
            {hidden ? 'Move to inbox' : 'Archive report'}
          </ReportActionLabel>
        )}
      </Button>
    </div>
  )
}
