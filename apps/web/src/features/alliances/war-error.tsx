import type { ReactNode } from 'react'
import { Button } from '../../ui/button'
import { ErrorBannerMessage } from '../../ui/error-banner'
import { ErrorDetails } from '../../ui/error-details'

export function WarError({
  operation,
  condition,
  message,
  children,
}: {
  operation: string
  condition: string
  message: string
  children?: ReactNode
}) {
  const report = [
    `Orbit Imperium / alliance.wars.${operation}`,
    `Operation: ${operation}`,
    `Condition: ${condition}`,
    `Build: ${import.meta.env.ORBIT_CLIENT_BUILD ?? 'development'}`,
  ].join('\n')
  return (
    <ErrorBannerMessage>
      <p role="alert">{message}</p>
      <ErrorDetails report={report} />
      {children}
    </ErrorBannerMessage>
  )
}

export function PublicAllianceError({
  result,
  label = 'Retry public profile',
}: {
  result: {
    error: string
    condition?: string
    operation: string
    retry: () => void
  }
  label?: string
}) {
  if (!result.condition) return null
  return (
    <WarError
      operation={result.operation}
      condition={result.condition}
      message={result.error}
    >
      <Button variant="secondary" size="small" onClick={result.retry}>
        {label}
      </Button>
    </WarError>
  )
}

export function MembershipReadError({
  condition,
  status,
  retained,
  retry,
}: {
  condition: string
  status: number
  retained: boolean
  retry: () => void
}) {
  const message = retained
    ? 'Your alliance couldn’t be refreshed. Retry to check your permissions before taking action.'
    : [401, 403, 404].includes(status)
      ? 'Your alliance access could not be confirmed. Refresh your membership to continue.'
      : 'Your alliance couldn’t be loaded. Check your connection and try again.'
  return (
    <WarError operation="Mine" condition={condition} message={message}>
      <Button variant="secondary" size="small" onClick={retry}>
        {retained ? 'Retry alliance refresh' : 'Retry membership'}
      </Button>
    </WarError>
  )
}
