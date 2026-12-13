import { PressProvider } from '../features/newspaper/data'
import { PageTip } from '../features/newspaper/entry'
import { SocialSession } from '../features/social/social-session'
import { bindingKey } from '../client-model/commands'
import { SettingsNavigation } from './settings-navigation'
import { useOidcConfig } from '../client-model/use-oidc'
import { useDispatchSession } from './dispatch-session-context'
import { GameShellFrame } from './game-shell-frame'
import { ArrivalScene } from '../features/arrival/arrival-scene'
import { TutorialExperienceAction } from '../features/tutorial/experience-action'
import { ConnectionScreen } from '../features/connection-screen'
import { GameplayBanNotice } from '../features/gameplay-ban-notice'
import { activeGameplayBanUntil } from '../client-model/game-projection'
import { VacationNotice } from '../features/vacation'
import { EmpireDeletionNotice } from '../features/empire-deletion'
import { ErrorBannerProvider, ErrorBannerSlot } from '../ui/error-banner'
import { useStore } from 'zustand'
import { hasUnreadMail } from '../client-model/inbox-unread'
import { ContentColumn } from '../ui/content-column'
import { missionHash } from '../features/salvage/log-link'
import { CommandHud } from '../features/command-hud/command-hud'
import { dispatchSearch } from './dispatch-location'
import {
  Outlet,
  useMatches,
  useNavigate,
  useRouterState,
} from '@tanstack/react-router'
import { useGameSession } from './session-context'
import { ScreenContext } from './screen-context'
import {
  resolveShellRoute,
  usesVisuallyHiddenHeading,
  type ShellParams,
} from './shell-route'
import { withoutBodySearch } from './page-search'
import { routeTarget } from './route-target'
import styles from './game-shell.module.css'
import { Heading, Text } from '../ui/typography'
import { Link } from '../ui/link'
import { ButtonLink } from '../ui/button'
import { StatePanel } from '../ui/state-panel'
import type { DispatchDraft } from '../features/missions'
import { useEffect, useLayoutEffect, useRef } from 'react'
import { bodyName, coordinates } from '../ui/format'
import { pageTitles } from './navigation-model'
import { ArrowLeft } from 'lucide-react'
import { developmentActivity, developmentBlockers } from './navigation-activity'
export function GameShell() {
  const { model, view, logout } = useGameSession()
  const banned = useStore(
    model.store,
    (state) => activeGameplayBanUntil(state) !== null,
  )
  const showArrival = view.protocol === 4 && view.arrival_pending && !banned
  const needsTutorial = view.protocol === 4 && !showArrival
  const hasTutorial = useStore(model.store, (state) => !!state.tutorial.data)
  const tutorialError = useStore(model.store, (state) => state.tutorial.error)
  useEffect(() => {
    if (needsTutorial) void model.tutorial.ensure()
  }, [model, needsTutorial, view.viewer_revision])

  if (showArrival) return <ArrivalScene />
  if (needsTutorial && !hasTutorial)
    return (
      <ConnectionScreen
        message={
          tutorialError ? 'Unable to load your game preferences.' : undefined
        }
        retry={() => void model.tutorial.ensure(true)}
        logout={logout}
      />
    )
  return (
    <ErrorBannerProvider model={model}>
      <GameShellContent />
    </ErrorBannerProvider>
  )
}

function GameShellContent() {
  const { state: accountConfig } = useOidcConfig()
  const accountUrl =
    accountConfig.status === 'ready'
      ? accountConfig.config.account_url
      : undefined
  const { commands, view, model, logout, universeName } = useGameSession()
  const banUntil = useStore(model.store, activeGameplayBanUntil)
  const unreadMail = useStore(model.store, hasUnreadMail)
  const dispatchSession = useDispatchSession()
  const navigate = useNavigate()
  const location = useRouterState({ select: (state) => state.location })
  const matches = useMatches()
  const leaf = matches[matches.length - 1]
  const params = leaf.params as ShellParams
  const search = leaf.search as {
    body?: string
    alliance?: string
    welcome?: string
    invitation?: string
    player?: string
  }
  const { route, body, canonicalPage, canonicalizing, parentAfterDestruction } =
    resolveShellRoute(
      leaf.staticData.page ?? null,
      params,
      search,
      view,
      universeName,
    )
  const { page } = route
  const pressEnabled =
    accountConfig.status === 'ready' &&
    accountConfig.config.newspaper === true &&
    view.protocol === 4
  const available = route.available && (page !== 'newspaper' || pressEnabled)
  const readingNewspaper = available && page === 'newspaper'
  const requestedBody = params.body ?? search.body
  useEffect(() => {
    if (parentAfterDestruction)
      void navigate({
        ...routeTarget(universeName, 'overview', parentAfterDestruction),
        state: { destroyedMoon: params.body },
        replace: true,
      })
  }, [navigate, parentAfterDestruction, params.body, universeName])
  const showMoonLoss =
    view.protocol === 4 &&
    view.destroyed_moons?.some(
      (lost) =>
        lost.moon === location.state.destroyedMoon && lost.parent === body?.id,
    )
  const abandonment = useStore(model.store, (state) =>
    [...state.attempts.values()].some((attempt) => {
      const command = attempt.envelope.command
      return (
        attempt.status === 'committed' &&
        command.type === 'World' &&
        command.action.type === 'AbandonPlanet' &&
        command.action.body === requestedBody
      )
    }),
  )
  useEffect(() => {
    if (
      abandonment &&
      requestedBody &&
      !view.bodies.some((b) => b.id === requestedBody)
    ) {
      const home = view.protocol === 4 ? view.homeworld_id : undefined
      void navigate({
        ...routeTarget(universeName, 'overview', home ?? view.bodies[0]?.id),
        replace: true,
      })
    }
  }, [abandonment, requestedBody, view, navigate, universeName])
  const heading = useRef<HTMLHeadingElement>(null)
  const previousPathname = useRef(location.pathname)
  const previousGalaxySite = useRef(location.search.site)
  // Default context is recorded once; later view changes must not silently select another planet.
  useEffect(() => {
    if (canonicalizing && body) {
      void navigate({
        ...routeTarget(
          universeName,
          canonicalPage,
          body.id,
          route.item ?? undefined,
        ),
        search: withoutBodySearch(location.search),
        hash: location.hash,
        replace: true,
      })
    }
  }, [
    canonicalizing,
    canonicalPage,
    body?.id,
    location.search,
    location.hash,
    page,
    route.item,
    universeName,
    navigate,
  ])
  useLayoutEffect(() => {
    document.title = `${available ? pageTitles[page] : 'Unavailable'} · ${universeName} · Orbit Imperium`
    // Browsing systems is an in-place interaction: keep the input/arrow focused.
    const browsingGalaxy =
      page === 'galaxy' &&
      available &&
      previousPathname.current === location.pathname &&
      (document.activeElement?.closest('[data-galaxy-navigation]') ||
        location.search.site ||
        previousGalaxySite.current)
    const narrowingInbox =
      page === 'messages' &&
      (document.activeElement?.closest('[data-inbox-search]') ||
        (previousPathname.current === location.pathname &&
          document.activeElement?.closest('[data-inbox-filters]')))
    const returningToReports =
      page === 'reports' &&
      /\/reports\/?$/.test(location.pathname) &&
      previousPathname.current?.startsWith(`${location.pathname}/`)
    const withinDispatch =
      page === 'dispatch' &&
      previousPathname.current !== location.pathname &&
      previousPathname.current.replace(/\/review\/?$/, '') ===
        location.pathname.replace(/\/review\/?$/, '')
    previousPathname.current = location.pathname
    previousGalaxySite.current = location.search.site
    if (browsingGalaxy || withinDispatch || narrowingInbox) return
    // Fragment links own their scroll destination; do not pull an editor link
    // back to the page heading after the router has scrolled to its section.
    if (location.hash) {
      document.getElementById(location.hash)?.focus({ preventScroll: true })
      return
    }
    heading.current?.focus({ preventScroll: !!returningToReports })
    if (returningToReports) return
    const frame = requestAnimationFrame(() => {
      // Scroll restoration can run after the commit. Never steal focus back
      // if the player has already moved into a control or opened the menu.
      if (document.activeElement === heading.current)
        heading.current?.scrollIntoView({ block: 'nearest' })
    })
    return () => cancelAnimationFrame(frame)
  }, [
    location.pathname,
    location.searchStr,
    location.hash,
    available,
    page,
    universeName,
  ])
  function prepareDispatch(draft: DispatchDraft) {
    if (!body) return
    const origin =
      draft.origin && view.bodies.some((b) => b.id === draft.origin)
        ? draft.origin
        : body.id
    void model.recordPresence('BodyVisit', origin)
    void navigate({
      ...routeTarget(universeName, 'dispatch', origin),
      search: dispatchSearch(draft),
      state: {
        dispatchEditor: dispatchSession.prepare(!!draft.reviewOnOpen),
        dispatchSession: dispatchSession.id,
        dispatchObservation: {
          ships: draft.ships,
          speed: draft.speed,
          target: draft.target,
          observedAt: draft.observedAt,
          suggestRecyclers: draft.suggestRecyclers,
        },
      },
    })
  }
  function selectBody(id: string) {
    void model.recordPresence('BodyVisit', id)
    void navigate({
      ...routeTarget(
        universeName,
        available ? page : 'overview',
        id,
        available ? (route.item ?? undefined) : undefined,
      ),
      ...(available
        ? {
            ...(page === 'dispatch' && !location.state.dispatchReview
              ? {
                  state: {
                    dispatchEditor:
                      location.state.dispatchEditor ?? location.state.__TSR_key,
                  },
                }
              : {}),
            search: withoutBodySearch(location.search),
            hash: location.hash,
          }
        : {}),
    })
  }
  const hideRouteHeading = usesVisuallyHiddenHeading(
    page,
    available,
    view.protocol,
  )
  const title = !available
    ? 'Destination unavailable'
    : page === 'overview'
      ? `Empire — ${body ? bodyName(body) : 'Planet'} ${body ? coordinates(body) : ''}`
      : pageTitles[page]
  return (
    <PressProvider enabled={pressEnabled}>
      <GameShellFrame
        accountUrl={accountUrl}
        readingNewspaper={readingNewspaper}
        sidebar={
          page === 'settings' || page === 'rewards' ? (
            <SettingsNavigation
              universeName={universeName}
              body={body?.id}
              protocol={view.protocol}
            />
          ) : undefined
        }
        view={view}
        body={body}
        page={page}
        universeName={universeName}
        unreadMail={unreadMail}
        activity={developmentActivity(model.store.getState(), body?.id)}
        blockers={developmentBlockers(model.store.getState(), body?.id)}
        onSelectBody={selectBody}
        onLogout={() => void logout()}
        onVisit={(p) =>
          void model.recordPresence(
            [
              'overview',
              'resources',
              'resource-settings',
              'facilities',
              'shipyard',
              'defense',
              'dispatch',
            ].includes(p)
              ? 'BodyVisit'
              : 'AccountVisit',
            [
              'overview',
              'resources',
              'resource-settings',
              'facilities',
              'shipyard',
              'defense',
              'dispatch',
            ].includes(p)
              ? (body?.id ?? null)
              : null,
          )
        }
        footer={
          <CommandHud
            body={body?.id}
            onDraft={prepareDispatch}
            quietReading={readingNewspaper}
            readingLog={
              available && page === 'galaxy' && location.hash === missionHash
            }
          />
        }
      >
        <ContentColumn
          as="main"
          width={
            page === 'briefing'
              ? 'reading'
              : page === 'dispatch'
                ? 'focused'
                : 'full'
          }
          id="main"
          tabIndex={-1}
          className={styles['work-area']}
        >
          {!(available && page === 'settings' && route.item === 'game') && (
            <GameplayBanNotice
              settingsLink={routeTarget(
                universeName,
                'settings',
                body?.id,
                'game',
              )}
            />
          )}
          <ErrorBannerSlot model={model} />
          {showMoonLoss && (
            <Text role="status">
              Your moon was destroyed. You are viewing its parent planet.
            </Text>
          )}
          {view.protocol === 4 && (
            <EmpireDeletionNotice
              deletion={view.empire_deletion}
              body={body?.id}
              universeName={universeName}
            />
          )}
          <div
            className={
              hideRouteHeading ? styles.routeHeading : styles['page-heading']
            }
          >
            {page === 'dispatch' && view.protocol !== 4 && (
              <ButtonLink
                variant="secondary"
                size="icon-small"
                aria-label="Back to fleets"
                title="Back to fleets"
                {...routeTarget(universeName, 'fleets', body?.id)}
              >
                <ArrowLeft size={18} aria-hidden="true" />
              </ButtonLink>
            )}
            <Heading level={1} tabIndex={-1} ref={heading}>
              {title}
            </Heading>
            <TutorialExperienceAction page={page} />
          </div>
          {!available ? (
            <StatePanel title="Choose an available destination">
              <Text>{route?.reason}</Text>
              <Link
                {...routeTarget(universeName, 'overview', view.bodies[0]?.id)}
              >
                Open your universe overview
              </Link>
            </StatePanel>
          ) : (
            <ScreenContext.Provider
              value={{
                universeName,
                commands,
                view,
                model,
                logout,
                route,
                body,
                prepareDispatch,
                accountUrl,
              }}
            >
              {page === 'fleets' && view.protocol !== 4 && (
                <ButtonLink
                  {...routeTarget(universeName, 'dispatch', body?.id)}
                >
                  Dispatch Fleet
                </ButtonLink>
              )}
              {banUntil === null && (
                <VacationNotice
                  vacation={view.protocol === 4 ? view.vacation : undefined}
                  body={body?.id}
                  universeName={universeName}
                />
              )}
              {/* Mount once at the canonical route, avoiding duplicate reads during redirects. */}
              {!canonicalizing && (
                <SocialSession key={bindingKey(view.binding)} model={model}>
                  <Outlet />
                  {pressEnabled && <PageTip />}
                </SocialSession>
              )}
            </ScreenContext.Provider>
          )}
        </ContentColumn>
      </GameShellFrame>
    </PressProvider>
  )
}
