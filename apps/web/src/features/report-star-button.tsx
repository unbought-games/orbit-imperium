import { ReportActionLabel } from './report-reader-actions'
import { Star } from 'lucide-react'
import { useStore } from 'zustand'
import type { Coordinator } from '../client-model/coordinator'
import { projectedReportHeader } from '../client-model/report-state'
import { Button } from '../ui/button'
import { pendingReportVisibility } from './report-visibility'

export function ReportStarButton({
  model,
  report,
  disabled = false,
  reader = false,
}: {
  model: Coordinator
  report: string
  reader?: boolean
  disabled?: boolean
}) {
  const state = useStore(model.store)
  const header = projectedReportHeader(
    state.reportHeaders,
    state.attempts.values(),
    report,
  )
  const starred = !!header?.starred
  const actionLabel = starred ? 'Unstar report' : 'Star report'
  return (
    <Button
      variant="ghost"
      size={reader ? 'icon-large' : 'icon'}
      aria-label={actionLabel}
      aria-pressed={starred}
      title={
        starred
          ? 'Protected from list archiving. Unstar report.'
          : 'Star to protect from list archiving'
      }
      disabled={
        disabled ||
        !state.ready ||
        !!pendingReportVisibility(state.attempts.values(), report)
      }
      onClick={() =>
        void model.send({
          type: 'World',
          action: { type: 'SetReportStarred', report, starred: !starred },
        })
      }
    >
      <Star
        size={16}
        aria-hidden="true"
        fill={starred ? 'currentColor' : 'none'}
      />
      {reader && <ReportActionLabel>{actionLabel}</ReportActionLabel>}
    </Button>
  )
}
