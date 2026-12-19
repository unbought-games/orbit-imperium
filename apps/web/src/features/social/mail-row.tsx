import { staffPortrait } from '../newspaper/staff-portrait'
import { useGameScreen } from '../../shell/screen-context'
import { routeTarget } from '../../shell/route-target'
import { Link } from '../../ui/link'
import { ReportFleetBadge } from '../report-fleet-badge'
import { ReportPreviewFacts } from '../report-preview-facts'
import { ReportVisibilityButton } from '../report-visibility-button'
import { PlayerName } from '../player-name'
import type { MailItem } from './mail-items'
import type { MailScope } from './mail-folders'
import { inboxTimestamp } from './presentation'
import styles from './mailbox.module.css'

export function MailRow({
  item,
  scope,
  now,
  selection,
  fleetStatusId,
  onOpenReport,
}: {
  fleetStatusId: string | undefined
  item: MailItem
  scope: MailScope
  onOpenReport: () => void
  selection?: {
    checked: boolean
    disabled: boolean
    toggle: (shift: boolean) => void
  }
  now: number
}) {
  const { model, universeName, body } = useGameScreen()
  const exactTime = new Date(item.at).toLocaleString()
  const portrait =
    item.kind === 'notice' && item.byline ? staffPortrait(item.byline) : null
  const Icon = item.icon
  const scan = item.kind === 'report' && item.header.kind === 'Espionage'
  const subject =
    scan && item.preview ? item.title + ' · ' + item.preview : item.title
  const name =
    item.kind === 'conversation'
      ? 'Open conversation with ' + item.title
      : subject
  const target =
    item.kind === 'report'
      ? { report: item.id }
      : item.kind === 'circular'
        ? { circular: item.id }
        : item.kind === 'notice'
          ? { notice: item.id }
          : { player: item.id }
  const origin =
    scope !== 'Inbox' || item.kind === 'conversation' ? { folder: scope } : {}
  return (
    <article
      className={styles.row}
      data-fleet={!!fleetStatusId}
      data-unread={item.unread}
      data-selected={selection?.checked}
    >
      {selection ? (
        <label className={styles.rowCheck}>
          <input
            type="checkbox"
            aria-describedby={fleetStatusId}
            aria-label={'Select ' + subject + ' · ' + exactTime}
            checked={selection.checked}
            disabled={selection.disabled}
            onChange={(e) =>
              selection.toggle(
                'shiftKey' in e.nativeEvent && !!e.nativeEvent.shiftKey,
              )
            }
          />
        </label>
      ) : (
        <span
          aria-hidden="true"
          className={styles.mark}
          data-tone={item.tone}
          data-portrait={portrait ? true : undefined}
        >
          {item.kind === 'conversation'
            ? Array.from(item.title.trim())[0]?.toLocaleUpperCase()
            : (portrait ?? <Icon size={16} />)}
        </span>
      )}
      <div className={styles.rowBody}>
        <div className={styles.rowSubject}>
          {selection ? (
            <span className={styles.rowLink}>{item.title}</span>
          ) : (
            <Link
              className={styles.rowLink}
              title={exactTime}
              aria-describedby={fleetStatusId}
              {...(item.kind === 'application'
                ? routeTarget(
                    universeName,
                    'alliance',
                    body?.id,
                    `applications/${item.id}`,
                  )
                : {
                    ...routeTarget(universeName, 'messages', body?.id),
                    search: { ...target, ...origin },
                  })}
              onClick={item.kind === 'report' ? onOpenReport : undefined}
              aria-label={name + (item.unread ? ' · Unread' : '')}
            >
              {item.kind === 'conversation' ? (
                <PlayerName
                  player={item.id}
                  fallback={item.title}
                  interactive={false}
                  linkAlliance={false}
                />
              ) : (
                item.title
              )}
            </Link>
          )}
          {fleetStatusId && <ReportFleetBadge id={fleetStatusId} />}
        </div>
        <div className={styles.summaryLine}>
          {item.preview && (
            <span className={styles.rowSummary} data-scan={scan}>
              {item.preview}
            </span>
          )}
          <ReportPreviewFacts facts={item.facts} />
        </div>
        {item.kind === 'report' && <ReportPreviewFacts facts={item.strength} />}
      </div>
      <span className={styles.typeLabel}>{item.label}</span>
      <div className={styles.rowEnd}>
        <time
          dateTime={new Date(item.at).toISOString()}
          title={exactTime}
          aria-label={exactTime}
        >
          {inboxTimestamp(item.at, now)}
        </time>
        {!selection && item.kind === 'report' && (
          <div className={styles.quickActions}>
            <ReportVisibilityButton
              model={model}
              report={item.id}
              hidden={item.header.hidden}
              disabled={false}
              compact
            />
          </div>
        )}
      </div>
    </article>
  )
}
