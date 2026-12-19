import type { ComponentProps, ReactNode } from 'react'
import { useGameScreen } from '../../shell/screen-context'
import { routeTarget } from '../../shell/route-target'
import { Link } from '../../ui/link'
import { ErrorDetails } from '../../ui/error-details'
import { Button } from '../../ui/button'
import { mailCondition } from '../social/mail-problem'
import type { PressSearch } from './model'
import { revealComposer } from './composer-focus'
import styles from './newspaper.module.css'
export function PressLink({
  search = {},
  ...props
}: { search?: PressSearch; children: ReactNode } & Pick<
  ComponentProps<'a'>,
  'className' | 'aria-current' | 'onClick' | 'title' | 'aria-label'
>) {
  const { universeName, body } = useGameScreen()
  return (
    <Link
      {...routeTarget(universeName, 'newspaper', body?.id)}
      activeOptions={{ exact: true, includeSearch: true }}
      search={search}
      {...props}
    />
  )
}
export function PressProblem({
  operation,
  error,
  retry,
  message,
}: {
  operation: string
  error: unknown
  retry?: () => void
  message: string
}) {
  return (
    <div className={styles.problem}>
      <p role="alert">{message}</p>
      {retry && (
        <Button size="small" variant="secondary" onClick={retry}>
          Retry
        </Button>
      )}
      <ErrorDetails
        onOpen={revealComposer}
        report={[
          'PRESS_' + operation.toUpperCase().replaceAll(' ', '_'),
          'Operation: ' + operation,
          'Condition: ' + mailCondition(error),
          'Build: ' + (import.meta.env.ORBIT_CLIENT_BUILD || 'development'),
        ].join('\n')}
      />
    </div>
  )
}
