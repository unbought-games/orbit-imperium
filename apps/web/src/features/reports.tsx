import { MailProblem, mailCondition } from './social/mail-problem'
import { ReportReaderActions } from './report-reader-actions'
import { orbReportGlance } from './command-hud/report-glance'
import { PlayerBotLabels } from './player-name'
import { MailTime, ReaderBack, ReaderHeading } from './social/mail-letter'
import { reportQuery } from '../client-model/report-query'
import { useReportPagination } from './use-report-pagination'
import { useTutorial } from './tutorial/use-tutorial'
import { siteContext } from './tutorial/model'
import { SiteEncounterReport } from './tutorial/site-report'
import { useReportReturn } from './use-report-return'
import { ReportAttackButton } from './report-attack-button'
import { useReportCleanup } from './use-report-cleanup'
import { useState } from 'react'
import { useMobileLayout } from '../ui/use-mobile-layout'
import { useMarkShownReportsRead } from './use-mark-shown-reports-read'
import { useReportSelection } from './use-report-selection'
import { ReportStarButton } from './report-star-button'
import {
  ReportTriageControls,
  type ReportPanel,
} from './report-triage-controls'
import { defaultReportOptions } from './report-list-options'
import { ReportSelectionBar } from './report-selection-bar'
import { ErrorBannerMessage } from '../ui/error-banner'
import controlStyles from './report-controls.module.css'
import { triageReports, type ReportFolder } from './report-triage'
import { ReportSimulation } from './combat-simulation'
import { ReportShareControl } from './report-share-control'
import { useProfileSource } from '../shell/player-profiles-context'
import { Link } from '../ui/link'
import { Button, ButtonLink } from '../ui/button'
import { ArrowRight, FileText, X } from 'lucide-react'
import { EmptyState } from '../ui/empty-state'
import { resolveDestination } from '../shell/routes'
import { Section } from '../ui/section'
import { Text } from '../ui/typography'
import { ReportListRow } from './report-list-row'
import {
  outboundFleetTargets,
  reportHasOutboundFleet,
} from './report-outbound-fleets'
import { TaskHeader } from '../ui/task-header'
import { SegmentedControl } from '../ui/segmented-control'
import styles from './reports.module.css'
import type { Coordinator } from '../client-model/coordinator'
import { routeTarget } from '../shell/route-target'
import { ReportObservation } from './report-observation'
import { reportFailure } from './report-failure'
import { ReportVisibilityButton } from './report-visibility-button'
import { useReports } from './use-reports'
import type { DispatchDraft } from './missions'
import { useStore } from 'zustand'
import { useShallow } from 'zustand/react/shallow'
import { currentServerTime } from '../client-model/game-projection'
import { Popover } from '../ui/popover'
import { reportAge, reportKindLabel } from './report-preview'
import { exactTime } from './mission-presentation'
export function Reports({
  model,
  universe,
  origin,
  item,
  onDraft,
  fromInbox = false,
  returnToReportsFilter = false,
}: {
  returnToReportsFilter?: boolean
  fromInbox?: boolean
  model: Coordinator
  universe: string
  origin: string
  item: string | null
  onDraft: (draft: DispatchDraft) => void
}) {
  const reportReturn = useReportReturn(
    universe,
    origin,
    fromInbox,
    returnToReportsFilter,
  )
  const backTarget = {
    ...routeTarget(universe, fromInbox ? 'messages' : 'reports', origin),
    search: returnToReportsFilter ? { folder: 'Reports' as const } : {},
  }
  const backLabel =
    fromInbox && !returnToReportsFilter ? 'Back to inbox' : 'Back to reports'
  const backLink = (
    <ReaderBack
      label={backLabel}
      target={backTarget}
      onClick={() => void model.recordPresence('AccountVisit', null)}
    />
  )
  const [folder, setFolder] = useState<ReportFolder>('inbox')
  const archived = folder === 'archived'
  const mobile = useMobileLayout()
  const [selecting, setSelecting] = useState(false)
  const [panel, setPanel] = useState<ReportPanel>(null)
  const [options, setOptions] = useState(defaultReportOptions)
  const selection = useReportSelection(model)
  const { selected, select: setSelected } = selection
  const cleanup = useReportCleanup(model, () => setSelected(new Set()))
  const filtered = options.status !== 'all' || options.kind !== 'all'
  const now = useStore(model.store, currentServerTime)
  const outboundTargets = useStore(
    model.store,
    useShallow(outboundFleetTargets),
  )
  const {
    page,
    detail,
    error,
    loading,
    loadingMore,
    changingVisibility,
    more,
    retry,
  } = useReports(
    model,
    item,
    reportQuery(options, archived),
    cleanup.submitting,
  )
  const cleanupReports = useReports(
    model,
    null,
    reportQuery(defaultReportOptions, false),
    panel !== 'cleanup' || cleanup.submitting,
    true,
  )
  const sentinel = useReportPagination(
    !item &&
      !!page?.has_more &&
      !loading &&
      !loadingMore &&
      !changingVisibility &&
      !error &&
      !cleanup.submitting &&
      !selection.markingRead &&
      panel === null,
    page?.next_cursor,
    more,
  )

  const visible = triageReports(
    page?.items ?? [],
    options.sort,
    false,
    options.status,
    false,
    folder,
    options.kind,
  )
  const folderCount =
    page?.items.filter((r) => r.hidden === archived).length ?? 0
  const markAll = useMarkShownReportsRead(
    model,
    visible.map((report) => report.id),
  )
  // Selection operates on loaded rows and stays usable during background reads.
  const complete = !!page
  const busy =
    cleanup.submitting ||
    changingVisibility ||
    selection.markingRead ||
    markAll.busy
  const selectionBar = (
    <ReportSelectionBar
      visible={visible}
      selected={selected}
      select={setSelected}
      archived={archived}
      disabled={!complete || busy}
      cleanup={cleanup}
      markingRead={selection.markingRead}
      onMarkRead={!mobile ? (ids) => void selection.markRead(ids) : undefined}
      onCancel={() => {
        setSelecting(false)
        setSelected(new Set())
      }}
    />
  )
  const loadingList =
    (loading || loadingMore) && (!page || page.has_more) && !visible.length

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
    <Section className={item ? styles.detail : styles.screen}>
      {!item && (
        <TaskHeader>
          <div className={styles.headerHeading}>
            <div className={styles.managementTitle}>
              <ReaderBack
                label="Back to messages"
                target={{
                  ...routeTarget(universe, 'messages', origin),
                  search: { folder: 'Reports' },
                }}
              />
              <h2>Manage reports</h2>
            </div>
            <SegmentedControl<ReportFolder>
              label="Report folder"
              options={[
                { value: 'inbox', label: 'Inbox' },
                { value: 'archived', label: 'Archived' },
              ]}
              value={folder}
              disabled={busy}
              onChange={(next) => {
                setFolder(next)
                setPanel(null)
                setSelected(new Set())
              }}
            />
            {!mobile && selectionBar}
          </div>
          <ReportTriageControls
            markAll={markAll}
            panel={panel}
            setPanel={setPanel}
            options={options}
            change={(next) => {
              setOptions(next)
              setSelected(new Set())
            }}
            selecting={selecting}
            allowSelectionMode={mobile}
            setSelecting={(next) => {
              setSelecting(next)
              setSelected(new Set())
            }}
            archived={archived}
            disabled={busy}
            complete={!!cleanupReports.page && !cleanupReports.page.has_more}
            reports={cleanupReports.page?.items ?? []}
            cleanup={cleanup}
            now={now}
          />
        </TaskHeader>
      )}
      {item && !detail && <ReaderHeading title="Report" back={backLink} />}
      {error !== null && (
        <MailProblem
          message={failure.message}
          site={item ? 'MAIL-REPORT-DETAIL' : 'MAIL-REPORT-LIST'}
          operation={item ? 'Open report ' + item : 'Load report list'}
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
              <ReportReaderActions key={detail.header.id}>
                <ReportStarButton
                  reader
                  model={model}
                  report={detail.header.id}
                />
                {detail.payload.kind === 'Espionage' && (
                  <ReportSimulation
                    key={detail.header.id}
                    model={model}
                    report={detail.payload}
                    reportId={detail.header.id}
                  />
                )}
                {['Combat', 'ContactLost', 'Espionage'].includes(
                  detail.payload.kind,
                ) && (
                  <ReportShareControl model={model} report={detail.header.id} />
                )}
                <ReportVisibilityButton
                  model={model}
                  report={detail.header.id}
                  hidden={detail.header.hidden}
                  compact
                  disabled={false}
                  onCommitted={reportReturn.onCommitted}
                  key={detail.header.id}
                  detail={{ shared: !!detail.header.shared }}
                />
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
      ) : item ? (
        error === null && (
          <Text role="status">
            {loading ? 'Fetching this report…' : 'This report is unavailable.'}
          </Text>
        )
      ) : page ? (
        <>
          {loadingList && error === null && (
            <Text role="status">
              {archived ? 'Loading archived reports…' : 'Loading reports…'}
            </Text>
          )}
          {cleanupReports.error && panel === 'cleanup' && (
            <Text tone="danger" role="alert">
              Unable to load reports for cleanup.{' '}
              <Button onClick={cleanupReports.retry}>Retry cleanup</Button>
            </Text>
          )}
          {filtered && (
            <div
              className={controlStyles.filters}
              aria-label="Active report filters"
              role="group"
            >
              {options.kind !== 'all' && (
                <Button
                  variant="ghost"
                  aria-label={`Remove ${reportKindLabel(options.kind)} filter`}
                  onClick={() => {
                    setOptions({ ...options, kind: 'all' })
                    setSelected(new Set())
                  }}
                >
                  {reportKindLabel(options.kind)}
                  <X size={16} aria-hidden="true" />
                </Button>
              )}
              {options.status !== 'all' && (
                <Button
                  variant="ghost"
                  aria-label={`Remove ${options.status} filter`}
                  onClick={() => {
                    setOptions({ ...options, status: 'all' })
                    setSelected(new Set())
                  }}
                >
                  {options.status === 'unread' ? 'Unread' : 'Starred'}
                  <X size={16} aria-hidden="true" />
                </Button>
              )}
            </div>
          )}
          {mobile && selecting && selectionBar}
          {markAll.feedback && <p role="status">{markAll.feedback}</p>}
          {markAll.error && <p role="alert">{markAll.error}</p>}
          {selection.error && (
            <Text tone="danger" role="alert">
              {selection.error}
            </Text>
          )}
          {selection.markingRead && (
            <Text role="status">Marking reports as read…</Text>
          )}
          {cleanup.error && panel !== 'cleanup' && (
            <ErrorBannerMessage>
              <p role="alert">{cleanup.error}</p>
            </ErrorBannerMessage>
          )}
          {cleanup.submitting && <Text role="status">Archiving reports…</Text>}
          {!visible.length && error === null && !page.has_more && (
            <EmptyState
              className={styles.emptyReports}
              icon={FileText}
              eyebrow={archived ? 'Archived' : 'Inbox'}
              title={
                folderCount || filtered
                  ? 'No reports match these filters.'
                  : 'No reports to show.'
              }
              description={
                folderCount || filtered
                  ? 'Try a different filter.'
                  : archived
                    ? 'Reports you archive appear here. Use Move to inbox to restore them.'
                    : 'Fleet arrivals, espionage findings, and battle outcomes will appear here as your missions unfold.'
              }
              actions={
                folderCount || filtered ? (
                  <Button
                    onClick={() => {
                      setOptions(defaultReportOptions)
                      setSelected(new Set())
                    }}
                  >
                    Clear filters
                  </Button>
                ) : (
                  model.view &&
                  resolveDestination(
                    {
                      universe: model.view.binding.universe,
                      body: origin,
                      page: 'galaxy',
                    },
                    model.view,
                  ).available && (
                    <ButtonLink {...routeTarget(universe, 'galaxy', origin)}>
                      Explore the galaxy{' '}
                      <ArrowRight size={16} aria-hidden="true" />
                    </ButtonLink>
                  )
                )
              }
            />
          )}
          {visible.map((r) => (
            <ReportListRow
              key={r.id}
              report={r}
              onOpen={reportReturn.rememberList}
              playerNames={page.player_names}
              model={model}
              universe={universe}
              origin={origin}
              now={now}
              fleetEnRoute={reportHasOutboundFleet(r.preview, outboundTargets)}
              sort={options.sort}
              selected={selected.has(r.id)}
              desktopSelection={!mobile}
              onSelect={
                !mobile || selecting
                  ? (checked, shift) =>
                      selection.toggle(
                        visible.map((r) => r.id),
                        r.id,
                        checked,
                        !mobile && shift,
                      )
                  : undefined
              }
              selectionDisabled={!complete || busy}
              disabled={
                (mobile && selecting && !complete) ||
                cleanup.submitting ||
                selection.markingRead
              }
            />
          ))}
          {page.has_more && page.next_cursor && (
            <div ref={sentinel}>
              <Button
                disabled={loading || loadingMore || changingVisibility}
                onClick={() => void more()}
              >
                {loadingMore ? 'Loading reports…' : 'Load more reports'}
              </Button>
            </div>
          )}
        </>
      ) : error === null ? (
        <Text role="status">Loading report history…</Text>
      ) : null}
    </Section>
  )
}
