import { useState } from 'react'
import styles from './mailbox.module.css'
import { Button } from '../../ui/button'
import { Disclosure } from '../../ui/disclosure'
import { ErrorBannerMessage } from '../../ui/error-banner'
export function MailProblem({
  message,
  site,
  operation,
  condition,
  retry,
  label = 'Retry',
}: {
  message: string
  site: string
  operation: string
  condition: string
  retry: () => void
  label?: string
}) {
  const [copied, setCopied] = useState('')
  const report = [
    site,
    operation,
    condition,
    'Build: ' + (import.meta.env.ORBIT_CLIENT_BUILD || 'development'),
  ].join('\n')
  return (
    <ErrorBannerMessage>
      <div className={styles.problem}>
        <p role="alert">{message}</p>
        <Button variant="secondary" size="small" onClick={retry}>
          {label}
        </Button>
        <Disclosure summary="Details">
          <pre>{report}</pre>
          <Button
            variant="ghost"
            size="small"
            onClick={async () => {
              try {
                await navigator.clipboard.writeText(report)
                setCopied('Copied')
              } catch {
                setCopied('Select the report above to copy it.')
              }
            }}
          >
            Copy details
          </Button>
          <span role="status">{copied}</span>
        </Disclosure>
      </div>
    </ErrorBannerMessage>
  )
}

export function mailCondition(error: unknown) {
  if (error instanceof Error)
    return ('status' in error ? `HTTP ${error.status}: ` : '') + error.message
  if (error && typeof error === 'object') {
    const status =
      'status' in error && typeof error.status === 'number'
        ? 'HTTP ' + error.status
        : ''
    const code =
      'code' in error && typeof error.code === 'string' ? error.code : ''
    if (status || code) return [status, code].filter(Boolean).join(' · ')
  }
  return typeof error === 'string'
    ? error
    : 'The operation did not return a confirmed result.'
}
