import { routeTarget } from './route-target'
import { withoutBodySearch } from './page-search'
import { Navigate, useLocation } from '@tanstack/react-router'
import { useAuthSession } from './auth-context'
import { GameShell } from './game-shell'
import { InvalidRoute } from './invalid-route'

export function ProtectedGame() {
  const { runtime } = useAuthSession()
  const location = useLocation()
  const { href } = location
  if (runtime.status === 'anonymous') {
    if (href === '/index.html') return <Navigate to="/" replace />
    return href.startsWith('/u/') ? (
      <Navigate to="/login" search={{ redirect: href }} replace />
    ) : (
      <InvalidRoute />
    )
  }
  // Public invitations and shared clippings carry stable universe IDs until sign-in.
  const allianceEntry = /^\/u\/([0-9a-f-]{36})\/alliance(?:[?#]|$)/i.exec(href)
  const newspaperEntry =
    location.search.section === 'article' && location.search.clipping
      ? /^\/u\/([0-9a-f-]{36})\/newspaper(?:[?#]|$)/i.exec(href)
      : null
  const publicEntry = allianceEntry ?? newspaperEntry
  if (publicEntry && runtime.status === 'authenticated') {
    const membership = runtime.session.memberships.find(
      (m) => m.universe === publicEntry[1],
    )
    if (membership)
      return (
        <Navigate
          {...routeTarget(
            membership.universe_name,
            newspaperEntry ? 'newspaper' : 'alliance',
            location.search.body,
          )}
          search={withoutBodySearch(location.search)}
          hash={location.hash}
          replace
        />
      )
  }
  return <GameShell />
}
