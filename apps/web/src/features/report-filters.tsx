import { useRef, useState, type ReactNode, type RefObject } from 'react'
import { ListFilter } from 'lucide-react'
import { Button } from '../ui/button'
import { Field, Select } from '../ui/form'
import { ActionPopover } from '../ui/action-popover'
import { ActionSheet } from '../ui/action-sheet'
import { useMobileLayout } from '../ui/use-mobile-layout'
import { reportKindLabel } from './report-preview'
import { reportTypes, type ReportListOptions } from './report-list-options'
import styles from './report-controls.module.css'

export function ReportFilters({
  options,
  change,
  disabled,
}: {
  options: ReportListOptions
  change: (options: ReportListOptions) => void
  disabled: boolean
}) {
  const filterTrigger = useRef<HTMLButtonElement>(null)
  const [open, setOpen] = useState(false)
  const filtered = options.kind !== 'all' || options.status !== 'all'
  const filterForm = (
    <div className={styles.fields}>
      <Field>
        Report type
        <Select
          value={options.kind}
          onChange={(event) => change({ ...options, kind: event.target.value })}
          disabled={disabled}
        >
          <option value="all">All types</option>
          {reportTypes.map((kind) => (
            <option key={kind} value={kind}>
              {reportKindLabel(kind)}
            </option>
          ))}
        </Select>
      </Field>
      <Field>
        Status
        <Select
          value={options.status}
          onChange={(event) =>
            change({
              ...options,
              status: event.target.value as ReportListOptions['status'],
            })
          }
          disabled={disabled}
        >
          <option value="all">All reports</option>
          <option value="unread">Unread</option>
          <option value="starred">Starred</option>
        </Select>
      </Field>
    </div>
  )
  return (
    <>
      <div className={styles.tools} role="group" aria-label="Report tools">
        <Button
          ref={filterTrigger}
          variant="ghost"
          size="icon-touch"
          aria-label="Filter reports"
          title="Filter reports"
          aria-pressed={filtered}
          aria-expanded={open}
          disabled={disabled}
          onClick={() => setOpen(!open)}
        >
          <ListFilter size={16} aria-hidden="true" />
        </Button>
      </div>
      <ReportControlPanel
        title="Filter reports"
        open={open}
        onClose={() => setOpen(false)}
        anchor={filterTrigger}
      >
        {filterForm}
      </ReportControlPanel>
    </>
  )
}
export function ReportControlPanel({
  title,
  open,
  onClose,
  anchor,
  children,
}: {
  title: string
  open: boolean
  onClose: () => void
  anchor: RefObject<HTMLButtonElement | null>
  children: ReactNode
}) {
  const mobile = useMobileLayout()
  const presentation = {
    title,
    open,
    onOpenChange: (next: boolean) => {
      if (!next) onClose()
    },
  }
  return mobile ? (
    <ActionSheet {...presentation} returnFocusRef={anchor}>
      {children}
    </ActionSheet>
  ) : (
    <ActionPopover {...presentation} anchorRef={anchor}>
      {children}
    </ActionPopover>
  )
}
