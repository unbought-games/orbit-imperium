import { ReportFleetBadge } from './report-fleet-badge'
import { ReportPreviewFacts } from './report-preview-facts'
import { usePlayerDisplays } from '../shell/player-profiles-context'
import { CoordinateLink } from './coordinate-link'
import type { components } from '../contracts'
import type { Coordinator } from '../client-model/coordinator'
import { routeTarget } from '../shell/route-target'
import { Link } from '../ui/link'
import { orbReportGlance } from './command-hud/report-glance'
import mail from './social/mailbox.module.css'
import type { PlayerNames } from './player-label'
import { coordinates } from '../ui/format'
import { exactTime } from './mission-presentation'
import {
  reportListPreview,
  reportKindLabel,
  deliveryRoute,
  reportAge,
  reportListTitle,
  reportListIdentity,
} from './report-preview'
import { ReportVisibilityButton } from './report-visibility-button'
import styles from './reports.module.css'

export function ReportListRow({
  report,
  inboxTarget,
  subject,
  playerNames,
  model,
  universe,
  origin,
  now,
  fleetStatusId,
  disabled,
  onOpen,
}: {
  report: components['schemas']['ReportHeader4']
  inboxTarget?: { report: string; folder: 'Reports' | 'Archived' }
  subject?: string
  playerNames?: PlayerNames
  model: Coordinator
  universe: string
  origin: string
  now: number
  fleetStatusId?: string
  disabled: boolean
  onOpen?: () => void
}) {
  const profiles = usePlayerDisplays()
  const preview = reportListPreview(report)
  const outcome =
    (report.preview?.kind === 'Combat' ||
      report.preview?.kind === 'SiteEncounter') &&
    report.preview.outcome
      ? reportListTitle(report, model.binding?.player)
      : undefined
  const identity = reportListIdentity(
    report.preview,
    model.binding?.player,
    playerNames,
    report.player_alliances,
    profiles,
  )
  const route = deliveryRoute(report.preview)
  const kindLabel = reportKindLabel(report.kind)
  // Keep established report names when the inbox subject only changes their casing.
  const heading =
    subject && subject.toLowerCase() !== kindLabel.toLowerCase()
      ? subject
      : (outcome?.title ?? kindLabel)
  const identityLabel =
    identity && !heading.endsWith(' ' + identity) ? identity : ''
  const title = [heading, identityLabel, route].filter(Boolean).join(' · ')
  const glance = orbReportGlance(report, model.binding?.player)
  const Icon = glance.icon
  const coordinateLink = preview.coordinates &&
    !route &&
    report.preview?.kind !== 'SiteEncounter' && (
      <CoordinateLink
        at={preview.coordinates}
        origin={origin}
        target={
          preview.targetKind ??
          (report.kind === 'Harvested' ? 'debris' : 'planet')
        }
        className={styles.location}
      >
        {coordinates({ coordinates: preview.coordinates })}
      </CoordinateLink>
    )
  const scanAddress = report.kind === 'Espionage' && !identityLabel
  const locationDetail =
    report.preview?.kind === 'SiteEncounter'
      ? preview.location
      : !scanAddress && coordinateLink
  const showIdentity = route || identityLabel || locationDetail
  const unreadId = report.read ? undefined : `report-unread-${report.id}`
  return (
    <article
      className={mail.row}
      data-report-row=""
      data-fleet={!!fleetStatusId}
      data-unread={!report.read}
      aria-label={
        title +
        (report.kind === 'Espionage' ? ' · ' : ' report ') +
        exactTime(report.observed_at)
      }
    >
      <span className={mail.mark} data-tone={glance.tone} aria-hidden="true">
        <Icon size={16} />
      </span>
      <div className={mail.rowBody}>
        <div className={mail.rowSubject}>
          <Link
            className={mail.rowLink}
            aria-label={title}
            aria-describedby={
              [unreadId, fleetStatusId].filter(Boolean).join(' ') || undefined
            }
            {...(inboxTarget
              ? {
                  ...routeTarget(universe, 'messages', origin),
                  search: inboxTarget,
                }
              : routeTarget(universe, 'reports', origin, report.id))}
            onClick={(event) => {
              if (
                !event.metaKey &&
                !event.ctrlKey &&
                !event.shiftKey &&
                !event.altKey
              )
                onOpen?.()
              void model.recordPresence('AccountVisit', null)
            }}
          >
            {heading}
          </Link>
          {unreadId && (
            <span className={mail.srOnly} id={unreadId}>
              Unread
            </span>
          )}
          {scanAddress && coordinateLink}
          {fleetStatusId && <ReportFleetBadge id={fleetStatusId} />}
        </div>
        {(showIdentity || preview.facts.length > 0) && (
          <div className={mail.summaryLine}>
            {showIdentity && (
              <div className={styles.reportIdentity}>
                {route && <span className={styles.deliveryRoute}>{route}</span>}
                {identityLabel && <span>{identityLabel}</span>}
                {locationDetail}
              </div>
            )}
            <ReportPreviewFacts facts={preview.facts} />
          </div>
        )}
        <ReportPreviewFacts facts={preview.strength} />
      </div>

      <span className={mail.typeLabel}>
        {report.hidden ? 'Archived' : reportKindLabel(report.kind)}
      </span>
      <div className={mail.rowEnd}>
        <time
          dateTime={new Date(report.observed_at).toISOString()}
          title={exactTime(report.observed_at)}
        >
          {reportAge(report.observed_at, now)}
        </time>
        <div className={mail.quickActions}>
          <ReportVisibilityButton
            model={model}
            report={report.id}
            hidden={report.hidden}
            disabled={disabled}
            compact
          />
        </div>
      </div>
    </article>
  )
}
