import { useContext, useEffect, useState } from 'react'
import { AuthContext } from '../../shell/auth-context'
import { bindingKey, type Binding } from '../../client-model/commands'
import { HttpError } from '../../adapters/http'
import { openingRequest, type OpeningOperation } from './opening-api'
import { ContractDataError } from '../../client-model/contract-error'

const pollInterval = 30_000

type Reading = { scope: string } & Awaited<ReturnType<typeof openingRequest>>
type Failure = { scope: string; operation: OpeningOperation; report: string }

export function useOpening(
  binding: Binding | undefined | null,
  eligible: boolean,
  visiting: boolean,
) {
  const auth = useContext(AuthContext)
  const csrf =
    auth?.runtime.status === 'authenticated' ? auth.runtime.session.csrf : ''
  const scope = eligible && binding && csrf ? bindingKey(binding) : ''
  const [reading, setReading] = useState<Reading | null>(null)
  const [failure, setFailure] = useState<Failure | null>(null)
  const [attempt, setAttempt] = useState(0)
  const current = scope && reading?.scope === scope ? reading : null
  const open = current?.open ?? false
  const observed = current?.observed ?? false
  // Discovery follows the mounted destination. Reading the map, including the
  // last ordinary system, never sends a visit. A hidden bookmark waits for sight.
  const operation = visiting && open && !observed ? 'discover' : 'status'
  useEffect(() => {
    if (!scope || !binding) return
    let live = true
    let pending = false
    let timer: ReturnType<typeof setTimeout>
    async function read() {
      if (!live || document.hidden || pending) return
      clearTimeout(timer)
      pending = true
      try {
        const value = await openingRequest(binding!, csrf, operation)
        if (!live) return
        setReading({ scope, ...value })
        setFailure(null)
        // Keep an open map in sync through the transition from Vigil to salvage.
        if (value.beat !== 'salvage' && operation === 'status')
          timer = setTimeout(read, pollInterval)
      } catch (error) {
        if (!live) return
        const condition =
          error instanceof HttpError
            ? `HTTP ${error.status} (${error.code})`
            : error instanceof ContractDataError
              ? 'Invalid opening status'
              : 'Network request did not complete'
        if (operation === 'status' && !(error instanceof ContractDataError)) {
          const http = error instanceof HttpError ? error : null
          if (
            !http ||
            http.status >= 500 ||
            http.status === 429 ||
            http.status === 408
          )
            timer = setTimeout(
              read,
              Math.max(pollInterval, http?.retryAfterMs ?? 0),
            )
        }
        setFailure({
          scope,
          operation,
          report: [
            `S001_OPENING_${operation.toUpperCase()}`,
            `Operation: ${operation} at 1:101`,
            `Condition: ${condition}`,
            `Universe: ${binding!.universe}`,
            `Epoch: ${binding!.epoch}`,
            `Build: ${import.meta.env.ORBIT_CLIENT_BUILD ?? 'development'}`,
          ].join('\n'),
        })
      } finally {
        pending = false
      }
    }
    void read()
    document.addEventListener('visibilitychange', read)
    return () => {
      live = false
      clearTimeout(timer)
      document.removeEventListener('visibilitychange', read)
    }
  }, [scope, csrf, operation, attempt])
  return {
    open,
    salvage: current?.beat === 'salvage',
    loading: !!scope && !current && failure?.scope !== scope,
    failure: failure?.scope === scope ? failure : null,
    retry: () => setAttempt((n) => n + 1),
  }
}
