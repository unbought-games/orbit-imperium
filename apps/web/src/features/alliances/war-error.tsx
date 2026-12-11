import type { ReactNode } from 'react'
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
