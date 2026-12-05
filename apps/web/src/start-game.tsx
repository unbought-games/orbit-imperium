import { matchPublicRoute } from './public-route-patterns'
import { startAnalytics } from './adapters/optional-services'
import { configureInstalledViewport } from './adapters/installed-viewport'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from '@tanstack/react-router'
import { createAppRouter } from './router'
import { browserDependencies, loadInitialRuntime } from './adapters/runtime'
import { BootstrapProvider } from './shell/bootstrap-context'
import { ConnectionScreen } from './features/connection-screen'
export async function startGame() {
  // A returning session can redirect straight from / into the game. Homepage
  // canonical/share data must not survive that client-side navigation.
  const homeMetadata = document.querySelectorAll('[data-orbit-home-head]')
  if (homeMetadata.length) {
    homeMetadata.forEach((node) => node.remove())
    document.title = 'Orbit Imperium'
  }
  configureInstalledViewport()
  const root = createRoot(document.getElementById('root')!)
  // Local UX playground; no session, membership, or backend changes.
  if (import.meta.env.DEV && location.pathname === '/identity-playground') {
    const { IdentityPlayground } = await import('./dev/identity-playground')
    root.render(<IdentityPlayground />)
    return
  }
  if (import.meta.env.DEV && location.pathname === '/supporter-preview') {
    const { SupporterPreview } = await import('./features/supporter-preview')
    root.render(<SupporterPreview />)
    return
  }
  if (import.meta.env.DEV && location.pathname === '/action-sheet-playground') {
    const { ActionSheetPlayground } = await import(
      './dev/action-sheet-playground'
    )
    root.render(<ActionSheetPlayground />)
    return
  }
  if (import.meta.env.DEV && location.pathname === '/hud-playground') {
    const { HudPlayground } = await import('./dev/hud/hud-playground')
    root.render(<HudPlayground />)
    return
  }
  if (import.meta.env.DEV && location.pathname === '/detail-playground') {
    const { DetailPlayground } = await import('./dev/detail-playground')
    root.render(<DetailPlayground />)
    return
  }
  const issue = matchPublicRoute('pressEdition', location.pathname)
  if (issue) {
    const { PublicEdition } = await import(
      './features/newspaper/public-edition'
    )
    root.render(<PublicEdition universe={issue[1]} id={issue[2]} />)
    return
  }
  const category = matchPublicRoute('pressSection', location.pathname)
  const author =
    matchPublicRoute('pressAuthor', location.pathname) ??
    matchPublicRoute('pressDirectory', location.pathname)
  const pressDirectory = author ?? category
  if (pressDirectory) {
    const { PublicDirectory } = await import(
      './features/newspaper/public-authors'
    )
    const query = new URLSearchParams(location.search)
    root.render(
      <PublicDirectory
        universe={pressDirectory[1]}
        id={author?.[2]}
        category={category ? query.get('name')?.trim() : undefined}
        cursor={query.get('before') ?? undefined}
      />,
    )
    return
  }
  const clipping = matchPublicRoute('clipping', location.pathname)
  if (clipping) {
    const { PublicClipping } = await import(
      './features/newspaper/public-clipping'
    )
    const printed = document.getElementById('printed-clipping')?.textContent
    root.render(
      <PublicClipping
        universe={clipping[1]}
        id={clipping[2]}
        initial={printed ? JSON.parse(printed) : undefined}
      />,
    )
    return
  }
  const empireProfile = matchPublicRoute('empire', location.pathname)
  if (empireProfile) {
    const { EmpireProfilePage } = await import(
      './features/empire-history/profile-page'
    )
    root.render(<EmpireProfilePage player={empireProfile[1]} />)
    return
  }
  const orbitProfile = matchPublicRoute('profile', location.pathname)
  if (orbitProfile || location.pathname === '/profile') {
    const { OrbitProfilePage } = await import(
      './features/empire-history/overview-page'
    )
    root.render(<OrbitProfilePage profile={orbitProfile?.[1]} />)
    return
  }
  const commemoration = matchPublicRoute('commemoration', location.pathname)
  if (commemoration) {
    const { CommemorationPage } = await import(
      './features/empire-history/commemoration-page'
    )
    root.render(<CommemorationPage publication={commemoration[1]} />)
    return
  }
  const invitation = matchPublicRoute('invitation', location.pathname)
  if (invitation) {
    const { PublicAlliancePage } = await import(
      './features/alliances/public-page'
    )
    root.render(
      <PublicAlliancePage
        universe={invitation[1]}
        invitation={invitation[2]}
      />,
    )
    void startAnalytics()
    return
  }
  const directory =
    matchPublicRoute('directoryRoot', location.pathname) ??
    matchPublicRoute('directory', location.pathname)
  if (directory) {
    const { PublicRecruitmentDirectory } = await import(
      './features/alliances/recruitment-directory'
    )
    root.render(<PublicRecruitmentDirectory universe={directory[1]} />)
    void startAnalytics()
    return
  }
  const publicAlliance = matchPublicRoute('alliance', location.pathname)
  if (publicAlliance) {
    void startAnalytics()
    const { PublicAlliancePage } = await import(
      './features/alliances/public-page'
    )
    root.render(
      <PublicAlliancePage
        universe={publicAlliance[1]}
        alliance={publicAlliance[2]}
      />,
    )
    return
  }
  const shared = /^\/reports\/shared\/([^/]+)\/?$/i.exec(location.pathname)
  if (shared) {
    const { SharedReportPage } = await import('./features/shared-report-page')
    const printed = document.getElementById('printed-report')?.textContent
    root.render(
      <SharedReportPage
        token={shared[1]}
        initial={printed ? JSON.parse(printed) : undefined}
      />,
    )
    return
  }
  void startAnalytics()
  // Public /invite documents deliberately embed anonymous bootstrap data.
  // The recipient route must explicitly resolve the current session after OAuth;
  // otherwise a freshly signed-in invitee would be shown sign-in again forever.
  const initialRuntime = await loadInitialRuntime(
    browserDependencies(),
    /^\/invite\/[^/]+\/?$/.test(location.pathname),
    () => root.render(<ConnectionScreen />),
  )
  const router = createAppRouter()
  root.render(
    <BootstrapProvider initialRuntime={initialRuntime}>
      <RouterProvider router={router} />
    </BootstrapProvider>,
  )
}
