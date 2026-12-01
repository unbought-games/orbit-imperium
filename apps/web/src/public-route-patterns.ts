/** Shared by public page dispatch and the generated analytics route manifest. */
export const publicRoutes = {
  pressSection: '/newspaper/:universe/sections',
  pressDirectory: '/newspaper/:universe/authors',
  pressEdition: '/newspaper/:universe/editions/:edition',
  pressAuthor: '/newspaper/:universe/authors/:author',
  clipping: '/newspaper/:universe/clippings/:clipping',
  empire: '/profiles/empire/:player',
  profile: '/profiles/:profile',
  commemoration: '/commemorations/:publication',
  invitation: '/invite/:universe/:token',
  directoryRoot: '/alliances',
  directory: '/alliances/:universe',
  alliance: '/alliances/:universe/:alliance',
} as const
export function matchPublicRoute(
  route: keyof typeof publicRoutes,
  pathname: string,
) {
  const pattern = publicRoutes[route].replace(/:[a-z]+/g, '([^/]+)')
  const match = new RegExp(`^${pattern}/?$`, 'i').exec(pathname)
  if (
    match &&
    ['empire', 'profile', 'commemoration'].includes(route) &&
    !/^[0-9a-f-]+$/i.test(match[1])
  )
    return null
  return match
}
