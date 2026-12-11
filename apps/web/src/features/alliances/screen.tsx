import { Diplomacy } from './diplomacy'
import { MembershipReadError, PublicAllianceError, WarError } from './war-error'
import { activeGameplayBanUntil } from '../../client-model/game-projection'
import {
  gameplayBanMessage,
  gameplayBanReport,
} from '../../client-model/gameplay-ban'
import { ErrorDetails } from '../../ui/error-details'
import { InvitationLinks } from '../rewards/invitations'
import presentationStyles from './presentation.module.css'
import { PresentationPreview } from './presentation-preview'
import {
  allianceDestination,
  allianceDestinations,
  allianceSettingsDestinations,
  sameAllianceWorkspace,
  previousAllianceAction,
} from './navigation'
import { allianceSections } from './sections'
import { LoadingRegion } from '../../ui/loading-region'
import { ContentColumn } from '../../ui/content-column'
import { Plus, ArrowLeft, Users } from 'lucide-react'
import { EmptyState } from '../../ui/empty-state'
import { TaskHeader } from '../../ui/task-header'
import { CreateAlliance } from './create'
import { useGameScreen } from '../../shell/screen-context'
import { routeTarget } from '../../shell/route-target'
import { trackRecruitment } from '../../adapters/optional-services'
import { Recruit } from './recruit'
import { RecruitmentDirectory } from './recruitment-directory'
import { AllianceWelcome } from './welcome'
import {
  useProfilePlayers,
  useRefreshPlayerProfiles,
} from '../../shell/player-profiles-context'
import { AllianceDrafts, AllianceDraftContext } from './drafts'
import { useEffect, useLayoutEffect, useState } from 'react'
import { useStore } from 'zustand'
import {
  Link,
  useNavigate,
  useSearch,
  useBlocker,
} from '@tanstack/react-router'
import { bindingKey } from '../../client-model/commands'
import { AlliancesController, warCommands } from '../../client-model/alliances'
import { watchRecoveredMutations } from '../../client-model/bound-command-recovery'
import type { Coordinator } from '../../client-model/coordinator'
import { useGameSession } from '../../shell/session-context'
import { Button, ButtonLink } from '../../ui/button'
import { ConfirmAction, Markdown, Summary, type Run } from './shared'
import { usePublicAlliance } from '../../client-model/use-public-alliance'
import { ApplicationReview, ApplicationReviewError } from './application-review'
import { AllianceHall } from './hall'
import { AllianceIdentityHeader } from './visual-identity'
import { Roles } from './roles'
import { Roster, Applications, Settings, Audit } from './administration'
import styles from './alliances.module.css'
const identityActions = new Set([
  'Create',
  'Join',
  'Accept',
  'Leave',
  'Kick',
  'Disband',
  'Update',
  'SavePresentation',
  'Transfer',
])
export function AllianceScreen({
  creating = false,
  discovering = false,
}: {
  creating?: boolean
  discovering?: boolean
}) {
  const { model, view } = useGameSession()
  const search = useSearch({ strict: false }) as {
    alliance?: string
    welcome?: string
    invitation?: string
  }
  return (
    <AllianceWorkspace
      key={bindingKey(view.binding)}
      creating={creating}
      discovering={discovering}
      model={model}
      universe={view.binding.universe}
      player={view.binding.player}
      initialAlliance={search.alliance}
      welcome={search.welcome === '1'}
      invitation={search.invitation}
    />
  )
}
function AllianceWorkspace({
  creating,
  discovering,
  model,
  universe,
  player,
  initialAlliance,
  welcome,
  invitation,
}: {
  creating: boolean
  discovering: boolean
  model: Coordinator
  universe: string
  player: string
  initialAlliance?: string
  welcome: boolean
  invitation?: string
}) {
  const { universeName, body, view, route } = useGameScreen()
  const navigate = useNavigate()
  const allianceTarget = routeTarget(universeName, 'alliance', body?.id)
  const discoveryTarget = routeTarget(
    universeName,
    'alliance-discover',
    body?.id,
  )
  const [drafts] = useState(() => new AllianceDrafts())
  const hasEdits = () =>
    [...drafts.authored.values()].some(
      (value) =>
        !!value &&
        typeof value === 'object' &&
        'revision' in value &&
        value.revision !== undefined,
    )
  const blocker = useBlocker({
    shouldBlockFn: ({ current, next }) =>
      hasEdits() && !sameAllianceWorkspace(current.pathname, next.pathname),
    enableBeforeUnload: hasEdits,
    withResolver: true,
  })
  const [controller] = useState(
    () =>
      new AlliancesController({
        read: (query) => model.allianceQuery(query),
        command: (request) => model.allianceCommand(request),
        newId: model.newCommandId,
        onAccessLost: drafts.clear,
      }),
  )
  const state = useStore(controller.store)
  const refreshProfiles = useRefreshPlayerProfiles()
  const selected = initialAlliance
  const applicationId = route.item?.startsWith('applications/')
    ? route.item.split('/')[1]
    : undefined
  const [reviewed, setReviewed] = useState<{
    id: string
    message: string
  } | null>(null)
  useLayoutEffect(() => {
    controller.enterWorkspace()
  }, [controller, applicationId])
  useEffect(() => () => controller.clear(), [controller])
  useEffect(
    () =>
      watchRecoveredMutations(model.store, 'alliance', () => {
        void controller.refresh()
      }),
    [controller, model],
  )
  const detail = state.view?.alliance
  const publicAlliance = usePublicAlliance(
    universe,
    !welcome && selected && selected !== detail?.summary.id
      ? selected
      : undefined,
  )
  const refreshPublic = publicAlliance.retry
  useEffect(
    () =>
      model.store.subscribe((next, previous) => {
        if (
          next.view?.viewer_revision !== previous.view?.viewer_revision &&
          next.view
        ) {
          controller.refreshMembership()
          if (selected) refreshPublic()
        }
      }),
    [model, controller, selected, refreshPublic],
  )
  const banned = useStore(
    model.store,
    (state) => activeGameplayBanUntil(state) !== null,
  )
  const membershipReadFailure =
    state.refreshFailure ??
    (state.error && state.failure?.operation === 'Mine'
      ? state.failure
      : undefined)
  const commandError = state.failure?.operation === 'Mine' ? '' : state.error
  const busy =
    banned ||
    state.busy ||
    state.loading ||
    !!state.pending ||
    !!state.refreshFailure
  const complete = (action: Parameters<Run>[0]) => {
    if (
      (action.type === 'Accept' || action.type === 'Reject') &&
      action.application === applicationId
    )
      setReviewed({
        id: action.application,
        message:
          action.type === 'Accept'
            ? 'Application accepted.'
            : 'Application rejected.',
      })
    if (action.type === 'Join') trackRecruitment('joined')
    if (action.type === 'Apply') trackRecruitment('applied')
    if (identityActions.has(action.type) || warCommands.has(action.type))
      refreshProfiles()
    if (warCommands.has(action.type)) {
      if (selected) publicAlliance.retry()
      return
    }
    if (creating || discovering || selected) void navigate(allianceTarget)
  }
  const run: Run = async (action, expectedRevision) => {
    const ok = await controller.run(action, expectedRevision)
    if (ok) complete(action)
    else if (
      selected &&
      warCommands.has(action.type) &&
      !controller.store.getState().pending
    )
      publicAlliance.retry()
    return ok
  }
  const retryCommand = async () => {
    const pending = controller.store.getState().pending
    if (pending && (await controller.retry())) complete(pending.action)
    else if (selected && pending && warCommands.has(pending.action.type))
      publicAlliance.retry()
  }
  const tabs = allianceSections(detail ?? null)
  const { active, settingsSection } = allianceDestination(
    route.item,
    detail ?? null,
  )
  const previousAction = applicationId
    ? previousAllianceAction(state.pending?.action, applicationId)
    : null
  const visiblePlayers = applicationId
    ? (detail?.applications
        ?.filter((a) => a.id === applicationId)
        .map((a) => a.player) ?? [])
    : !detail || discovering || (selected && selected !== detail.summary.id)
      ? []
      : active === 'Members'
        ? (detail.members?.map((member) => member.player) ?? [])
        : active === 'Applications'
          ? (detail.applications?.map((application) => application.player) ??
            [])
          : active === 'Audit'
            ? (detail.audit?.flatMap((entry) => [
                entry.actor,
                ...(entry.subject?.player ? [entry.subject.player] : []),
              ]) ?? [])
            : active === 'Hall'
              ? (detail.posts?.map((post) => post.author) ?? [])
              : []
  useProfilePlayers(previousAction ? [] : visiblePlayers)
  const unsavedChanges = blocker.status === 'blocked' && (
    <PresentationPreview open onClose={() => blocker.reset?.()}>
      <div className={styles.screen}>
        <h2>Leave without saving?</h2>
        <p>Your alliance presentation has unsaved changes.</p>
        <Button
          variant="destructive"
          onClick={() => {
            drafts.clear()
            blocker.proceed?.()
          }}
        >
          Leave without saving
        </Button>
        <Button variant="secondary" onClick={() => blocker.reset?.()}>
          Keep editing
        </Button>
      </div>
    </PresentationPreview>
  )
  if (applicationId) {
    const failure = state.error
      ? state.failure
      : state.lastReviewFailure?.application === applicationId
        ? state.lastReviewFailure
        : undefined
    return (
      <>
        {unsavedChanges}
        <ApplicationReview
          applicationId={applicationId}
          view={previousAction ? null : state.view}
          loading={state.loading}
          busy={busy}
          run={run}
          outcome={
            reviewed?.id === applicationId ? reviewed.message : undefined
          }
        >
          {previousAction ? (
            <>
              <p role="status">
                Your previous alliance action is awaiting confirmation.
              </p>
              <div>
                <ButtonLink
                  variant="secondary"
                  {...routeTarget(
                    universeName,
                    'alliance',
                    body?.id,
                    previousAction.item,
                  )}
                >
                  {previousAction.label}
                </ButtonLink>
              </div>
            </>
          ) : (
            failure && (
              <ApplicationReviewError
                failure={failure}
                application={applicationId}
                uncertain={!!state.pending}
                retry={() =>
                  state.pending
                    ? void retryCommand()
                    : void controller.refresh()
                }
              />
            )
          )}
        </ApplicationReview>
      </>
    )
  }
  return (
    <AllianceDraftContext.Provider value={drafts}>
      {unsavedChanges}
      <ContentColumn
        as="section"
        width={creating ? 'focused' : 'full'}
        className={creating || discovering ? styles.screen : styles.myAlliance}
        aria-label="Alliances"
      >
        <TaskHeader
          title={
            creating
              ? 'Create alliance'
              : discovering
                ? 'Discover alliances'
                : 'My alliance'
          }
          centered={creating}
          leading={
            (creating || discovering) && (
              <ButtonLink
                variant="ghost"
                size="small"
                activeOptions={{ exact: true }}
                {...allianceTarget}
              >
                <ArrowLeft size={16} aria-hidden="true" />
                Back
              </ButtonLink>
            )
          }
        >
          {!creating && !discovering && detail && (
            <ButtonLink variant="secondary" size="inline" {...discoveryTarget}>
              Discover alliances
            </ButtonLink>
          )}
          {!creating && state.view && !detail && (
            <ButtonLink
              {...routeTarget(universeName, 'alliance-create', body?.id)}
            >
              <Plus size={16} aria-hidden="true" />
              Create Alliance
            </ButtonLink>
          )}
        </TaskHeader>
        {membershipReadFailure && (
          <MembershipReadError
            condition={membershipReadFailure.condition}
            status={membershipReadFailure.status}
            retained={!!state.refreshFailure}
            retry={() => void controller.refreshMembership()}
          />
        )}
        {welcome && initialAlliance ? (
          <AllianceWelcome
            universe={universe}
            alliance={initialAlliance}
            invitation={invitation}
            view={state.view}
            run={run}
            busy={busy}
            error={commandError}
            retry={() => void controller.refresh()}
            pending={!!state.pending && !state.busy}
            retryCommand={() => void retryCommand()}
          />
        ) : (
          <LoadingRegion
            contentClassName={styles.stack}
            loading={state.loading && !state.view}
            label="Loading alliances…"
          >
            {commandError &&
            state.failure &&
            warCommands.has(state.failure.operation) ? (
              <WarError
                operation={state.failure.operation}
                condition={state.failure.condition}
                message={
                  state.pending
                    ? 'The war action could not be confirmed. Retry to check its result.'
                    : state.failure.status === 403
                      ? 'You need permission to manage wars. Check your alliance role.'
                      : 'The war or your alliance has changed. Review its current status and try again.'
                }
              />
            ) : (
              commandError && (
                <div>
                  <p role="alert">
                    {state.error === 'ActorBanned'
                      ? gameplayBanMessage
                      : state.error}
                  </p>
                  {state.error === 'ActorBanned' && (
                    <ErrorDetails
                      report={gameplayBanReport(
                        state.failure?.operation ?? 'Alliance action',
                      )}
                    />
                  )}
                  {!state.view && !state.pending && (
                    <Button
                      variant="secondary"
                      onClick={() => void controller.refresh()}
                    >
                      Try again
                    </Button>
                  )}
                </div>
              )
            )}
            {state.pending && !state.busy && (
              <div className={styles.review}>
                <p>
                  The last command may have reached the server. Retry the same
                  command to confirm its result before making another change.
                </p>
                <Button onClick={() => void retryCommand()}>
                  Retry last command
                </Button>
              </div>
            )}

            {creating ? (
              state.view &&
              (detail ? (
                <p>
                  You already belong to an alliance. Leave it before creating
                  another.
                </p>
              ) : (
                <CreateAlliance run={run} busy={busy} />
              ))
            ) : selected && selected !== detail?.summary.id ? (
              <>
                <ButtonLink variant="secondary" {...discoveryTarget}>
                  Back to alliances
                </ButtonLink>
                <LoadingRegion
                  contentClassName={styles.stack}
                  loading={!publicAlliance.data && !publicAlliance.error}
                  label="Loading alliance…"
                >
                  <PublicAllianceError result={publicAlliance} />
                  {publicAlliance.data ? (
                    <>
                      <Summary summary={publicAlliance.data.summary} />
                      <Markdown text={publicAlliance.data.public_text} />
                      <Diplomacy
                        subject={publicAlliance.data.summary}
                        wars={publicAlliance.data.wars ?? []}
                        own={detail}
                        busy={busy || !!publicAlliance.error}
                        run={run}
                      />
                      <Recruit
                        summary={publicAlliance.data.summary}
                        view={state.view}
                        run={run}
                        busy={busy || !!publicAlliance.error}
                      />
                    </>
                  ) : null}
                </LoadingRegion>
              </>
            ) : null}
            {!creating && state.view && (
              <div hidden={!!selected && selected !== detail?.summary.id}>
                <div className={styles.stack}>
                  {!discovering && detail ? (
                    <>
                      <AllianceIdentityHeader
                        summary={detail.summary}
                        background={detail.presentation?.hall.background}
                      />
                      <nav
                        className={presentationStyles.editorTabs}
                        aria-label="Alliance sections"
                      >
                        {tabs.map((name) => (
                          <Link
                            key={name}
                            {...routeTarget(
                              universeName,
                              'alliance',
                              body?.id,
                              allianceDestinations[
                                name as keyof typeof allianceDestinations
                              ],
                            )}
                            activeOptions={{ exact: true }}
                            aria-current={active === name ? 'page' : undefined}
                          >
                            {name}
                          </Link>
                        ))}
                      </nav>
                      {active === 'Hall' && (
                        <AllianceHall
                          detail={detail}
                          notice={state.notice}
                          player={player}
                          run={run}
                          busy={busy}
                          load={(cursor) => void controller.loadOlder(cursor)}
                        />
                      )}
                      {active === 'Members' && (
                        <Roster
                          detail={detail}
                          player={player}
                          run={run}
                          busy={busy}
                        />
                      )}
                      {active === 'Applications' && (
                        <Applications detail={detail} run={run} busy={busy} />
                      )}
                      {active === 'Roles' && (
                        <Roles detail={detail} run={run} busy={busy} />
                      )}
                      {active === 'Settings' && (
                        <Settings
                          rewardLinks={
                            <InvitationLinks
                              publicEnabled={!!detail.invitation}
                              entryPath={
                                detail.invitation
                                  ? `/invite/${detail.summary.universe}/${detail.invitation}`
                                  : `/alliances/${detail.summary.universe}/${detail.summary.id}`
                              }
                              alliance={{
                                universe_id: view.binding.universe,
                                epoch_id: view.binding.epoch,
                                alliance_id: detail.summary.id,
                              }}
                            />
                          }
                          section={settingsSection}
                          renderSectionLink={(name, current) => (
                            <Link
                              key={name}
                              {...routeTarget(
                                universeName,
                                'alliance',
                                body?.id,
                                `settings/${allianceSettingsDestinations[name]}`,
                              )}
                              activeOptions={{ exact: true }}
                              aria-current={current ? 'page' : undefined}
                            >
                              {name === 'Profile' ? 'Identity' : name}
                            </Link>
                          )}
                          detail={detail}
                          player={player}
                          run={run}
                          busy={busy}
                        />
                      )}
                      {active === 'Audit' && <Audit detail={detail} />}
                    </>
                  ) : (
                    <>
                      {discovering ? (
                        <RecruitmentDirectory
                          universe={universe}
                          model={model}
                          ownAlliance={detail?.summary.id}
                          onSelect={(id) => {
                            if (id === detail?.summary.id)
                              void navigate(allianceTarget)
                            else
                              void navigate({
                                ...discoveryTarget,
                                search: { alliance: id },
                              })
                          }}
                        />
                      ) : (
                        <EmptyState
                          icon={Users}
                          title="You’re not in an alliance yet."
                          description="Find commanders to build and explore with, or create an alliance of your own."
                          actions={
                            <ButtonLink {...discoveryTarget}>
                              Discover alliances
                            </ButtonLink>
                          }
                        />
                      )}
                      {!discovering &&
                        !detail &&
                        state.view.applications.length > 0 && (
                          <>
                            <h3>
                              Your applications (
                              {state.view.applications.length}
                              /5)
                            </h3>
                            {state.view.applications.map((application) => (
                              <article
                                className={styles.card}
                                key={application.id}
                              >
                                <h4>[{application.alliance_tag}]</h4>
                                <Markdown text={application.text} />
                                <ConfirmAction
                                  label={`Withdraw ${application.alliance_tag}`}
                                  description={`Withdraw your application to [${application.alliance_tag}]?`}
                                  disabled={busy}
                                  onConfirm={() =>
                                    run({
                                      type: 'Withdraw',
                                      application: application.id,
                                    })
                                  }
                                />
                              </article>
                            ))}
                          </>
                        )}
                    </>
                  )}
                </div>
              </div>
            )}
          </LoadingRegion>
        )}
      </ContentColumn>
    </AllianceDraftContext.Provider>
  )
}
