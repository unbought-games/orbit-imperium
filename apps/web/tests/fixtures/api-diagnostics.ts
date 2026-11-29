import type { Request, Route } from '@playwright/test'

/** Include operation discriminators without logging credentials, request IDs or payloads. */
function fixtureOperation(request: Request): string {
  const address = request.method() + ' ' + new URL(request.url()).pathname
  let payload
  try {
    payload = request.postDataJSON()
  } catch {
    return address + ' (invalid JSON)'
  }
  const command = payload?.gameplay?.command ?? payload?.command
  const types = Array.isArray(payload?.requests)
    ? payload.requests.map((item: { type?: unknown } | null) => item?.type)
    : [
        command?.action?.type ??
          command?.type ??
          payload?.query?.type ??
          payload?.request?.type ??
          payload?.action?.type ??
          payload?.source?.type ??
          payload?.type,
      ]
  const operations = [
    ...new Set(types.filter((type: unknown) => typeof type === 'string')),
  ]
  return operations.length
    ? address + ' (' + operations.join(', ') + ')'
    : address
}

/** Throw from the route callback so Playwright interrupts the active case,
 * including requests whose wrong URL or operation leaves a waiter pending. */
export function unexpectedFixtureApi(route: Route): never {
  throw new Error(
    'Unexpected fixture API operation: ' + fixtureOperation(route.request()),
  )
}

const startupMethods = new Map([
  ['/v1/bootstrap', 'GET'],
  ['/v1/auth/config', 'GET'],
  ['/v1/auth/entry', 'GET'],
  ['/v1/auth/enroll', 'POST'],
  ['/v1/announcements', 'GET'],
  ['/v1/session/renew', 'POST'],
])

export const isOrbitApiUrl = (url: URL) => url.pathname.startsWith('/v1/')
export const isRetiredApiUrl = (url: URL) => url.pathname.startsWith('/api/')
export const observesOrbitApi = (url: URL) => isOrbitApiUrl(url) || isRetiredApiUrl(url)

/** Embedded startup in server-backed journeys should require none of these reads. */
export function isStartupRead(url: URL) {
  return /^\/(?:v1|api\/v[1-4])\/(?:bootstrap|registration|session|universes\/[^/]+\/(?:binding|settings))$/.test(url.pathname)
}

/** Observe the method even when a scenario supplies its own page-level handler. */
export function checkFixtureStartupMethod(request: Request, orbitOrigin?: string) {
  const url = new URL(request.url())
  if (orbitOrigin && url.origin !== orbitOrigin) return
  if (isRetiredApiUrl(url))
    throw new Error('Retired fixture API route: ' + request.method() + ' ' + url.pathname)
  const method = startupMethods.get(url.pathname)
  if (method && request.method() !== method)
    throw new Error(
      'Unexpected fixture API operation: ' + fixtureOperation(request),
    )
}
