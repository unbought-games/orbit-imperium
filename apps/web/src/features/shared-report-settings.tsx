import { Share2 } from 'lucide-react'
import type { ReportQuery } from '../client-model/report-query'
import type { components } from '../contracts'
import { useAuthSession } from '../shell/auth-context'
import { useGameScreen } from '../shell/screen-context'
import { routeTarget } from '../shell/route-target'
import { Button } from '../ui/button'
import { ConfirmationButton } from '../ui/confirmation-button'
import { EmptyState } from '../ui/empty-state'
import { Link } from '../ui/link'
import { LoadingRegion } from '../ui/loading-region'
import { Text } from '../ui/typography'
import { orbReportGlance } from './command-hud/report-glance'
import { exactTime } from './mission-presentation'
import { MailTime } from './social/mail-letter'
import { useReportSharing } from './use-report-sharing'
import { useReports } from './use-reports'
import styles from './report-sharing.module.css'

const sharedReports: ReportQuery = {
  kind: null,
  filter: { shared_only: true, sort: 'newest' },
}

export function SharedReportSettings() {
  const { model } = useGameScreen()
  const { page, loading, error, retry, more, loadingMore } = useReports(
    model,
    null,
    sharedReports,
  )
  const items = page?.items.filter((row) => row.shared)
  return (
    <>
      <Text>
        Anyone with a link can read its report, including reports you’ve
        archived.
      </Text>
      <LoadingRegion loading={loading} label="Loading shared reports">
        {!!error && (
          <div role="alert">
            Couldn’t load shared reports.{' '}
            <Button variant="secondary" onClick={retry}>
              Retry
            </Button>
          </div>
        )}
        {items?.length ? (
          <ul className={styles.reportList}>
            {items.map((row) => (
              <SharedRow key={row.id} row={row} />
            ))}
          </ul>
        ) : (
          page &&
          !error &&
          !loading && (
            <EmptyState
              variant="compact"
              icon={Share2}
              title="No shared reports"
              description="Open a combat or espionage report and choose Share report to create a public link."
            />
          )
        )}
        {page?.has_more && (
          <Button variant="secondary" disabled={loadingMore} onClick={more}>
            Load more
          </Button>
        )}
      </LoadingRegion>
    </>
  )
}
function SharedRow({ row }: { row: components['schemas']['ReportHeader4'] }) {
  const { model, universeName, body } = useGameScreen()
  const { runtime } = useAuthSession()
  const { act, busy, error } = useReportSharing(
    model,
    runtime.status === 'authenticated' ? runtime.session.csrf : undefined,
    row.id,
  )
  const glance = orbReportGlance(row, model.binding?.player)
  const scan =
    row.kind === 'Espionage'
      ? [glance.title, glance.location, exactTime(row.observed_at)]
          .filter(Boolean)
          .join(' · ')
      : undefined
  return (
    <li>
      <div>
        <Link
          aria-label={scan}
          {...routeTarget(universeName, 'reports', body?.id, row.id)}
        >
          {glance.title}
        </Link>
        <small>
          {glance.location && <>{glance.location} · </>}
          <MailTime at={row.observed_at} />
        </small>
      </div>
      <ConfirmationButton
        variant="secondary"
        size="compact"
        aria-label={scan && 'Unshare ' + scan}
        disabled={busy}
        dialogTitle="Unshare this report?"
        review={
          scan ? (
            <>
              <p className={styles.scan}>{scan}</p>
              <p>
                The public link will stop working. Your report stays in its
                current folder.
              </p>
            </>
          ) : (
            <p>
              The public link for {glance.title} will stop working. Your report
              stays in its current folder.
            </p>
          )
        }
        confirmLabel="Unshare report"
        cancelLabel="Keep sharing"
        onConfirm={() => void act({ type: 'Revoke' })}
      >
        Unshare
      </ConfirmationButton>
      {error && <Text role="alert">{error}</Text>}
    </li>
  )
}
