import { ReportActionLabel } from './report-reader-actions'
import { useId, useRef, useState } from 'react'
import { createPortal, flushSync } from 'react-dom'
import { Share2, X } from 'lucide-react'
import type { Coordinator } from '../client-model/coordinator'
import { useAuthSession } from '../shell/auth-context'
import { Button } from '../ui/button'
import { Text } from '../ui/typography'
import { copyPendingReportLink, copyReportLink } from './copy-report-link'
import { sharedReportPath } from '../adapters/report-sharing'
import { useReportSharing } from './use-report-sharing'
import styles from './report-sharing.module.css'
export function ReportShareControl({
  model,
  report,
  onUseLink,
}: {
  model: Coordinator
  report: string
  onUseLink?: (url: string) => void
}) {
  const { runtime } = useAuthSession()
  const [open, setOpen] = useState(false)
  const dialog = useRef<HTMLDialogElement>(null)
  const opener = useRef<HTMLButtonElement>(null)
  const close = useRef<HTMLButtonElement>(null)
  const titleId = useId()
  const { status, busy, error, act } = useReportSharing(
    model,
    runtime.status === 'authenticated' ? runtime.session.csrf : undefined,
    report,
  )
  const link = useRef<HTMLInputElement>(null)
  const [feedback, setFeedback] = useState('')
  const [confirmed, setConfirmed] = useState(false)
  const url =
    confirmed && status?.token
      ? new URL(sharedReportPath(status.token), window.location.origin).href
      : ''
  async function copy() {
    if (!link.current) return
    const copied = await copyReportLink(link.current)
    setFeedback(
      copied
        ? 'Link copied.'
        : 'Automatic copying is unavailable. Select and copy the link above.',
    )
  }
  async function share() {
    setConfirmed(false)
    setFeedback('')
    if (!dialog.current?.open) {
      flushSync(() => setOpen(true))
      dialog.current?.showModal()
      close.current?.focus()
    }
    const pending = act({ type: 'Create' })
    const copied = copyPendingReportLink(
      pending.then((result) =>
        result?.token
          ? new URL(sharedReportPath(result.token), window.location.origin).href
          : undefined,
      ),
    )
    const result = await pending
    if (result?.token && dialog.current?.open) {
      flushSync(() => setConfirmed(true))
      if (await copied) setFeedback('Link copied.')
      else await copy()
    }
  }
  return (
    <>
      <Button
        ref={opener}
        type="button"
        variant="ghost"
        size="icon-large"
        aria-label="Share report"
        title="Share report"
        aria-haspopup="dialog"
        disabled={busy || runtime.status !== 'authenticated'}
        onClick={() => void share()}
      >
        <Share2 size={16} aria-hidden="true" />
        <ReportActionLabel>Share report</ReportActionLabel>
      </Button>
      {open &&
        runtime.status === 'authenticated' &&
        createPortal(
          <dialog
            ref={dialog}
            className={styles.dialog}
            aria-labelledby={titleId}
            onClose={() => {
              setOpen(false)
              if (opener.current?.isConnected)
                opener.current.focus({ preventScroll: true })
            }}
          >
            <div className={styles.dialogHeader}>
              <h2 id={titleId}>Share report</h2>
              <Button
                ref={close}
                variant="ghost"
                size="icon"
                aria-label="Close sharing"
                onClick={() => dialog.current?.close()}
              >
                <X size={18} aria-hidden="true" />
              </Button>
            </div>
            <div className={styles.settings}>
              {url ? (
                <>
                  <Text>
                    Anyone with this link can read the report. Manage it in
                    Settings under Shared reports.
                  </Text>
                  <label className={styles.link}>
                    Share link
                    <input
                      ref={link}
                      readOnly
                      value={url}
                      onFocus={(e) => e.target.select()}
                    />
                  </label>
                  <div className={styles.actions}>
                    {onUseLink && (
                      <Button
                        type="button"
                        onClick={() => {
                          onUseLink(url)
                          setOpen(false)
                        }}
                      >
                        Use in chat
                      </Button>
                    )}
                    <Button
                      variant={onUseLink ? 'secondary' : undefined}
                      onClick={() => void copy()}
                    >
                      Copy link
                    </Button>
                    <a href={url} target="_blank" rel="noreferrer">
                      Open public report
                    </a>
                  </div>
                  <Text role="status">{feedback}</Text>
                </>
              ) : busy ? (
                <Text role="status">Getting public link…</Text>
              ) : (
                <>
                  <Text role="alert">
                    {error || 'The sharing status has changed.'}
                  </Text>
                  <Button onClick={() => void share()}>Retry sharing</Button>
                </>
              )}
            </div>
          </dialog>,
          document.body,
        )}
    </>
  )
}
