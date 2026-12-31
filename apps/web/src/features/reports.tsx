import { MailProblem, mailCondition } from './social/mail-problem'
import { TipLink } from './newspaper/entry'
import { ReportReaderActions } from './report-reader-actions'
import { orbReportGlance } from './command-hud/report-glance'
import { PlayerBotLabels } from './player-name'
import { MailTime, ReaderBack, ReaderHeading } from './social/mail-letter'
import { useTutorial } from './tutorial/use-tutorial'
import { siteContext } from './tutorial/model'
import { SiteEncounterReport } from './tutorial/site-report'
import { ReportAttackButton } from './report-attack-button'
import { ReportStarButton } from './report-star-button'
import { canSimulateBattle } from './battle-simulation'
import { ReportSimulation } from './combat-simulation'
import { ReportShareControl } from './report-share-control'
import { useProfileSource } from '../shell/player-profiles-context'
import { Link } from '../ui/link'
import { Button } from '../ui/button'
import { Section } from '../ui/section'
import { Text } from '../ui/typography'
import styles from './reports.module.css'
import type { Coordinator } from '../client-model/coordinator'
import { routeTarget } from '../shell/route-target'
import { ReportObservation } from './report-observation'
import { reportFailure } from './report-failure'
import { ReportVisibilityButton } from './report-visibility-button'
import { useReports } from './use-reports'
import type { DispatchDraft } from './missions'
import { useStore } from 'zustand'
import { currentServerTime } from '../client-model/game-projection'
import { Popover } from '../ui/popover'
import { reportAge } from './report-preview'
import { exactTime } from './mission-presentation'
export function Reports({
  model,
  universe,
  origin,
  item,
  onDraft,
  onArchiveCommitted,
  backToList,
  fromInbox = false,
  returnFolder = 'Inbox',
}: {
  returnFolder?: 'Reports' | 'Archived' | 'Inbox'
  backToList: () => boolean
  onArchiveCommitted: (hidden: boolean) => void
  fromInbox?: boolean
  model: Coordinator
  universe: string
  origin: string
  item: string
  onDraft: (draft: DispatchDraft) => void
}) {
  const backTarget = {
    ...routeTarget(universe, fromInbox ? 'messages' : 'reports', origin),
    search:
      fromInbox && returnFolder !== 'Inbox' ? { folder: returnFolder } : {},
  }
  const backLabel = fromInbox
    ? 'Back to ' + returnFolder.toLowerCase()
    : 'Back to reports'
  const backLink = (
    <ReaderBack
      label={backLabel}
      target={backTarget}
      onClick={(event) => {
        void model.recordPresence('AccountVisit', null)
        if (
          !event.metaKey &&
          !event.ctrlKey &&
          !event.shiftKey &&
          !event.altKey &&
          backToList()
        )
          event.preventDefault()
      }}
    />
  )
  const now = useStore(model.store, currentServerTime)
  const { detail, error, loading, retry } = useReports(model, item)
  useProfileSource(
    detail && detail.header.id === item
      ? { type: 'Report', report: detail.header.id }
      : null,
    model.view?.viewer_revision,
  )
  const failure = reportFailure(error)
  const { data: tutorialData } = useTutorial()
  const combat = detail?.payload.kind === 'Combat' ? detail.payload : null
  const harvestAction =
    combat &&
    (BigInt(combat.debris.metal) > 0n ||
      BigInt(combat.debris.crystal) > 0n ||
      BigInt(combat.debris.deuterium) > 0n) ? (
      <Button
        onClick={() =>
          onDraft({
            coordinates: combat.target,
            mission: 'Harvest',
            observedAt: detail!.header.observed_at,
            suggestRecyclers: true,
          })
        }
      >
        Prepare harvest
      </Button>
    ) : null
  return (
    <Section className={styles.detail}>
      {item && !detail && <ReaderHeading title="Report" back={backLink} />}
      {error !== null && (
        <MailProblem
          message={failure.message}
          site="MAIL-REPORT-DETAIL"
          operation={'Open report ' + item}
          condition={mailCondition(error)}
          label={failure.reload ? 'Reload app' : 'Retry reports'}
          retry={failure.reload ? () => window.location.reload() : retry}
        />
      )}
      {detail ? (
        <>
          <ReaderHeading
            title={orbReportGlance(detail.header, model.binding?.player).title}
            back={backLink}
            metadata={
              <Popover
                label="Report time"
                className={styles.timestamp}
                trigger={<MailTime at={detail.header.observed_at} />}
              >
                <time
                  dateTime={new Date(detail.header.observed_at).toISOString()}
                >
                  {exactTime(detail.header.observed_at)} ·{' '}
                  {reportAge(detail.header.observed_at, now)}
                </time>
              </Popover>
            }
            actions={
              <ReportReaderActions
                key={detail.header.id}
                simulation={
                  (detail.payload.kind === 'Espionage' ||
                    (detail.payload.kind === 'Combat' &&
                      canSimulateBattle(
                        detail.payload,
                        model.binding?.player,
                      ))) && (
                    <ReportSimulation
                      key={detail.header.id}
                      model={model}
                      report={detail.payload}
                      reportId={detail.header.id}
                    />
                  )
                }
                archive={
                  <ReportVisibilityButton
                    model={model}
                    report={detail.header.id}
                    hidden={detail.header.hidden}
                    compact
                    disabled={false}
                    onCommitted={onArchiveCommitted}
                    key={detail.header.id}
                    detail
                  />
                }
              >
                <TipLink
                  context={detail.payload.kind + ' report'}
                  report={
                    ['Combat', 'ContactLost', 'Espionage'].includes(
                      detail.payload.kind,
                    )
                      ? detail.header.id
                      : undefined
                  }
                />
                <ReportStarButton
                  reader
                  model={model}
                  report={detail.header.id}
                />
                {['Combat', 'ContactLost', 'Espionage'].includes(
                  detail.payload.kind,
                ) && (
                  <ReportShareControl model={model} report={detail.header.id} />
                )}
              </ReportReaderActions>
            }
          />
          <PlayerBotLabels.Provider value={false}>
            {detail.payload.kind === 'SiteEncounter' ? (
              <SiteEncounterReport
                payload={detail.payload}
                viewer={model.binding?.player}
              />
            ) : (
              <ReportObservation
                hasReaderTitle
                siteName={
                  'destination' in detail.payload &&
                  detail.payload.destination.type === 'Site'
                    ? siteContext(
                        tutorialData,
                        detail.payload.destination.selection.id,
                      )?.title
                    : undefined
                }
                payload={detail.payload}
                viewer={model.binding?.player}
                playerNames={detail.player_names}
                playerAlliances={detail.player_alliances}
                combatActions={harvestAction}
                targetActions={
                  <ReportAttackButton
                    model={model}
                    payload={detail.payload}
                    observedAt={detail.header.observed_at}
                    onDraft={onDraft}
                  />
                }
              />
            )}
          </PlayerBotLabels.Provider>

          {detail.payload.kind === 'MoonCreated' &&
            model.view?.bodies.some(
              (body) =>
                detail.payload.kind === 'MoonCreated' &&
                body.id === detail.payload.body,
            ) && (
              <div className={styles.controls}>
                <Link
                  {...routeTarget(universe, 'facilities', detail.payload.body)}
                >
                  Inspect moon buildings
                </Link>
              </div>
            )}
          {detail.payload.kind === 'Colonized' && (
            <div className={styles.controls}>
              <Link
                data-touch-control=""
                {...routeTarget(universe, 'resources', detail.payload.body)}
              >
                Open colony resources
              </Link>
              <Button
                onClick={() => {
                  if (detail.payload.kind === 'Colonized')
                    onDraft({
                      origin: detail.payload.origin,
                      coordinates: detail.payload.destination_coordinates,
                      mission: 'Transport',
                      target: {
                        type: 'Body',
                        id: detail.payload.body,
                        expected_kind: 'Planet',
                        expected_owner: model.binding!.player,
                      },
                    })
                }}
              >
                Prepare transport to colony
              </Button>
              <Button
                onClick={() => {
                  if (detail.payload.kind === 'Colonized')
                    onDraft({
                      origin: detail.payload.origin,
                      coordinates: detail.payload.destination_coordinates,
                      mission: 'Deploy',
                      target: {
                        type: 'Body',
                        id: detail.payload.body,
                        expected_kind: 'Planet',
                        expected_owner: model.binding!.player,
                      },
                    })
                }}
              >
                Prepare deployment to colony
              </Button>
            </div>
          )}
        </>
      ) : (
        error === null && (
          <Text role="status">
            {loading ? 'Fetching this report…' : 'This report is unavailable.'}
          </Text>
        )
      )}
    </Section>
  )
}
