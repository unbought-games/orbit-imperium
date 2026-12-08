import { upcomingLevelOrders } from './progression/development-queue'
import { WorkQueue, UpcomingOrders } from './work-queue'
import { workSummaryTiming } from './work-summary-timing'
import { useUniverseName } from '../shell/session-context'
import type { BoundView } from '../client-model/commands'
import { routeTarget } from '../shell/route-target'
import { resolveDestination, type Page } from '../shell/routes'
import { bodyName, label } from '../ui/format'
import { Heading } from '../ui/typography'
import { Link } from '../ui/link'
import { Hammer, FlaskConical, Rocket, ArrowRight, X } from 'lucide-react'
import { useCountdown } from '../client-model/use-clock'
import styles from './work-summaries.module.css'
import { useContext } from 'react'
import { SessionContext } from '../shell/session-context'
import { pendingWork } from '../client-model/game-projection'
import { buildingProgress } from '../client-model/building-progress'
import { catalogPage } from '../shell/catalog-routes'
import { researchProgress } from '../client-model/research-progress'
import { elapsedProgress } from './overview-progress'
import { WorkCancellationButton } from './work-cancellation-button'
import { ResearchSummaryContent } from './research-summary-content'
import { CancellationReview } from './progression/active-work-details'
import { manufacturingQueue } from '../client-model/manufacturing-queue'
import { ManufacturingSummary } from './manufacturing-summary'
import { LevelWorkSummary } from './level-work-summary'
export function WorkSummaries({
  view,
  body,
  currentPage,
  includeResearch = true,
  only,
  layout = 'editorial',
}: {
  view: BoundView
  body: BoundView['bodies'][number]
  currentPage: Page
  includeResearch?: boolean
  only?: 'buildings' | 'research' | 'manufacturing'
  layout?: 'cards' | 'editorial' | 'compact' | 'directive'
}) {
  const universeName = useUniverseName()
  const countdown = useCountdown(
    view.sampled_at,
    layout !== 'cards' ? 'compact' : 'remaining',
  )
  const session = useContext(SessionContext)
  const state = session?.model.store.getState()
  // Keep the operation visible until cancellation is confirmed, like its control.
  const workView = state?.view ?? view
  const buildingWork = state ? buildingProgress(state, body.id) : null
  const researchWork = state ? researchProgress(state) : null
  const pending = session
    ? pendingWork(session.model.store.getState(), body.id)
    : null
  const construction =
    workView.constructions.find((x) => x.body === body.id) ??
    pending?.construction
  const confirmedResearch =
    workView.protocol !== 2 ? workView.progression.research_operation : null
  const research =
    confirmedResearch ??
    (pending?.research?.terms.type === 'Research'
      ? {
          ...pending.research.terms,
          due_at:
            pending.research.submittedAt + pending.research.terms.duration_ms,
        }
      : null)
  const queue = manufacturingQueue(view, body.id, pending?.manufacturing)
  const now = state
    ? view.sampled_at + Math.max(0, state.now - state.receivedAt)
    : view.sampled_at
  const researchPercent = confirmedResearch
    ? elapsedProgress(
        confirmedResearch.started_at,
        confirmedResearch.due_at,
        now,
      )
    : null
  const constructionPercent =
    construction &&
    'started_at' in construction &&
    construction.started_at !== undefined
      ? elapsedProgress(construction.started_at, construction.due_at, now)
      : null
  const researchHost = research
    ? view.bodies.find((entry) => entry.id === research.host)
    : null

  const summaries = [
    {
      category: 'buildings',
      title: 'Buildings',
      page:
        currentPage !== 'overview' &&
        construction &&
        ['RoboticsFactory', 'ResearchLab', 'Shipyard'].includes(
          construction.building,
        )
          ? 'facilities'
          : 'resources',
      icon: Hammer,
      name: construction
        ? `${label(construction.building)} · Level ${construction.target_level}`
        : 'No construction in progress.',
      due: construction?.due_at,
      work: buildingWork,
      cancelType: 'CancelConstruction' as const,
    },
    {
      category: 'research',
      title: 'Research',
      page: 'research',
      icon: FlaskConical,
      name: research
        ? `${label(research.research)} · Level ${research.target_level}`
        : 'No research in progress.',
      due: research?.due_at,
      work: researchWork,
      cancelType: 'CancelResearch' as const,
    },
    {
      category: 'manufacturing',
      title: 'Shipyard & defense',
      page: 'shipyard',
      icon: Rocket,
      name: 'No ships or defenses in production.',
    },
  ]
  return (
    <div
      className={`${styles.summaries} ${layout !== 'cards' ? styles.editorial : ''} ${layout === 'compact' ? styles.compact : ''} ${layout === 'directive' ? styles.directive : ''}`}
    >
      {summaries
        .filter(
          (x) =>
            (!only || x.category === only) &&
            (includeResearch || x.page !== 'research'),
        )
        .map(
          ({
            category,
            title,
            page,
            icon: Icon,
            name,
            due,
            work,
            cancelType,
          }) => {
            const showLink =
              page !== currentPage &&
              !(category === 'buildings' && currentPage === 'resources') &&
              !(
                category === 'buildings' &&
                !construction &&
                currentPage === 'facilities'
              )
            const enabled = resolveDestination(
              {
                universe: view.binding.universe,
                page: page as Page,
                body: body.id,
              },
              view,
            ).available
            const target =
              category === 'buildings' && construction
                ? routeTarget(
                    universeName,
                    catalogPage({
                      kind: 'Building',
                      id: construction.building,
                    }),
                    body.id,
                    construction.building,
                  )
                : category === 'research' && research
                  ? routeTarget(
                      universeName,
                      'research',
                      researchHost?.id ?? body.id,
                      research.research,
                    )
                  : null
            const compactWork =
              layout === 'compact' && target && work && due !== undefined
            const catalogWork = compactWork && currentPage !== 'overview'
            const host =
              category === 'research' && researchHost
                ? `Host ${bodyName(researchHost)} [${researchHost.coordinates.galaxy}:${researchHost.coordinates.system}:${researchHost.coordinates.position}]`
                : null
            const confirmed =
              category === 'buildings'
                ? workView.protocol !== 2
                  ? workView.constructions.find((x) => x.body === body.id)
                  : undefined
                : category === 'research'
                  ? confirmedResearch
                  : undefined
            const orders = upcomingLevelOrders(
              confirmed,
              workView,
              layout === 'directive' ? undefined : session?.model,
            )
            const cancel = layout !== 'directive' &&
              work &&
              session &&
              cancelType && (
                <WorkCancellationButton
                  model={session.model}
                  operationId={work.operationId}
                  kind={cancelType}
                  key={work.operationId ?? 'pending'}
                  dialogTitle={
                    cancelType === 'CancelConstruction'
                      ? 'Cancel construction?'
                      : 'Cancel research?'
                  }
                  review={
                    <CancellationReview
                      question={`Stop ${name}?`}
                      waiting={confirmed?.waiting?.length}
                      paid={work.paid}
                    />
                  }
                  variant={catalogWork ? 'ghost' : 'secondary'}
                  size={catalogWork ? 'icon-touch' : undefined}
                  title={
                    catalogWork
                      ? cancelType === 'CancelConstruction'
                        ? 'Cancel construction'
                        : 'Cancel research'
                      : undefined
                  }
                  aria-label={
                    cancelType === 'CancelConstruction'
                      ? 'Cancel construction'
                      : 'Cancel research'
                  }
                  disabled={!work.canCancel}
                  onConfirm={() => {
                    if (work.canCancel && work.operationId)
                      void session.model.send({
                        type: cancelType,
                        operation: work.operationId,
                      })
                  }}
                >
                  {catalogWork ? (
                    <X size={16} aria-hidden="true" />
                  ) : work.status === 'Cancelling' ? (
                    'Cancelling…'
                  ) : (
                    'Cancel'
                  )}
                </WorkCancellationButton>
              )
            return (
              <section
                className={`${styles.summary} ${compactWork ? styles.activeSummary : ''} ${(category === 'manufacturing' && queue.length > 0) || catalogWork ? styles.productionSummary : ''}`}
                key={title}
                aria-label={title}
              >
                <Heading level={2}>{title}</Heading>
                {catalogWork &&
                (category === 'buildings' ? construction : research) ? (
                  <WorkQueue
                    label={
                      category === 'buildings'
                        ? 'Construction queue'
                        : 'Research queue'
                    }
                    orders={orders}
                  >
                    <LevelWorkSummary
                      item={
                        category === 'buildings' && construction
                          ? { kind: 'Building', id: construction.building }
                          : { kind: 'Research', id: research!.research }
                      }
                      work={work}
                      target={target}
                      host={host}
                      percent={
                        category === 'buildings'
                          ? constructionPercent
                          : researchPercent
                      }
                      cancel={cancel}
                    />
                  </WorkQueue>
                ) : layout === 'directive' &&
                  category === 'research' &&
                  research &&
                  target ? (
                  <ResearchSummaryContent
                    research={research.research}
                    targetLevel={research.target_level}
                    target={target}
                    host={host}
                    work={researchWork}
                    countdown={countdown(research.due_at)}
                    percent={researchPercent}
                  />
                ) : category === 'manufacturing' && queue.length > 0 ? (
                  <ManufacturingSummary
                    queue={queue}
                    now={now}
                    countdown={countdown}
                  />
                ) : (
                  <div className={styles['summary-content']}>
                    <Icon aria-hidden="true" size={26} />
                    <p>
                      {compactWork ? (
                        <Link
                          data-touch-control=""
                          {...target}
                          className={styles.workLink}
                          title={host ?? undefined}
                          aria-description={host ?? undefined}
                        >
                          <span>{name}</span>{' '}
                          <span className={styles.workTiming}>
                            {workSummaryTiming(work.status, work.countdown)}
                          </span>
                        </Link>
                      ) : (
                        <>
                          {target ? (
                            <Link data-touch-control="" {...target}>
                              {name}
                            </Link>
                          ) : (
                            name
                          )}
                          {layout !== 'cards' &&
                            work &&
                            (work.status !== 'In progress' || host) && (
                              <small className={styles.workStatus}>
                                {[
                                  work.status !== 'In progress'
                                    ? work.status
                                    : null,
                                  host,
                                ]
                                  .filter(Boolean)
                                  .join(' · ')}
                              </small>
                            )}
                          {layout !== 'cards' &&
                            category === 'research' &&
                            researchPercent !== null && (
                              <progress
                                aria-label="Research estimated progress"
                                value={researchPercent}
                                max={100}
                              />
                            )}
                          {due !== undefined && (
                            <>
                              <strong>{countdown(due)}</strong>
                              {layout !== 'cards' && (
                                <time dateTime={new Date(due).toISOString()}>
                                  {new Date(due).toLocaleString(undefined, {
                                    dateStyle: 'medium',
                                    timeStyle: 'long',
                                  })}
                                </time>
                              )}
                            </>
                          )}
                        </>
                      )}
                    </p>
                  </div>
                )}
                {!catalogWork && orders.length > 0 && (
                  <UpcomingOrders
                    orders={orders}
                    className={
                      layout === 'directive' ? styles.directiveQueue : undefined
                    }
                  />
                )}
                <div className={styles.actions}>
                  {!catalogWork && cancel}
                  {showLink &&
                    (layout === 'directive' && research && target ? (
                      <ArrowRight size={18} aria-hidden="true" />
                    ) : enabled ? (
                      <Link
                        data-touch-control=""
                        {...routeTarget(universeName, page as Page, body.id)}
                      >
                        {currentPage === 'overview' && category !== 'research'
                          ? category === 'buildings'
                            ? 'Resources'
                            : 'Shipyard'
                          : `Open ${
                              category === 'manufacturing'
                                ? 'shipyard'
                                : category === 'buildings' &&
                                    ['resources', 'facilities'].includes(
                                      currentPage,
                                    )
                                  ? page
                                  : title.toLowerCase()
                            }`}{' '}
                        <ArrowRight size={12} aria-hidden="true" />
                      </Link>
                    ) : (
                      <span className={styles.unavailable}>
                        Unavailable in this universe
                      </span>
                    ))}
                  {category === 'buildings' &&
                    currentPage === 'overview' &&
                    resolveDestination(
                      {
                        universe: view.binding.universe,
                        page: 'facilities',
                        body: body.id,
                      },
                      view,
                    ).available && (
                      <Link
                        data-touch-control=""
                        {...routeTarget(universeName, 'facilities', body.id)}
                      >
                        Facilities <ArrowRight size={12} aria-hidden="true" />
                      </Link>
                    )}
                  {category === 'manufacturing' &&
                    currentPage !== 'defense' &&
                    resolveDestination(
                      {
                        universe: view.binding.universe,
                        page: 'defense',
                        body: body.id,
                      },
                      view,
                    ).available && (
                      <Link
                        data-touch-control=""
                        {...routeTarget(universeName, 'defense', body.id)}
                      >
                        {currentPage === 'overview'
                          ? 'Defense'
                          : 'Open defenses'}{' '}
                        <ArrowRight size={12} aria-hidden="true" />
                      </Link>
                    )}
                </div>
              </section>
            )
          },
        )}
    </div>
  )
}
