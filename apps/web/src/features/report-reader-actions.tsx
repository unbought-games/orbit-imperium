import { useId, useRef, useState, type ReactNode } from 'react'
import { Ellipsis } from 'lucide-react'
import { Button } from '../ui/button'
import { useDesktopNavigation } from '../shell/use-desktop-navigation'
import styles from './social/mail-reader.module.css'

export function ReportActionLabel({ children }: { children: string }) {
  return <span className={styles.reportActionLabel}>{children}</span>
}

export function ReportReaderActions({ children }: { children: ReactNode }) {
  const desktop = useDesktopNavigation()
  const [open, setOpen] = useState(false)
  const id = useId()
  const trigger = useRef<HTMLButtonElement>(null)
  return (
    <>
      {!desktop && (
        <Button
          ref={trigger}
          type="button"
          variant="ghost"
          size="icon-large"
          className={styles.options}
          aria-label="Report options"
          title="Report options"
          aria-expanded={open}
          aria-controls={id}
          onClick={() => setOpen(!open)}
        >
          <Ellipsis size={16} aria-hidden="true" />
        </Button>
      )}
      <div
        id={id}
        role="group"
        aria-label="Report actions"
        hidden={!desktop && !open}
        className={styles.reportActions}
        onClickCapture={(event) => {
          // The archive shortcut can activate the mounted control while this group is folded.
          if (
            !desktop &&
            !open &&
            event.currentTarget.contains(event.target as Node)
          )
            setOpen(true)
        }}
        onKeyDown={(event) => {
          if (
            !desktop &&
            event.key === 'Escape' &&
            event.currentTarget.contains(event.target as Node)
          ) {
            event.preventDefault()
            setOpen(false)
            trigger.current?.focus()
          }
        }}
      >
        {children}
      </div>
    </>
  )
}
