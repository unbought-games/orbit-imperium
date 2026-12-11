import { createStore } from 'zustand/vanilla'
import type { components } from '../contracts'
import { readRecruitmentAlliance } from '../adapters/alliances'
import { HttpError } from '../adapters/http'

type PublicAlliance = components['schemas']['PublicAlliance']
type State = {
  data: PublicAlliance | null
  error: string
  condition?: string
}

/** A transport or service outage does not invalidate a confirmed public record. */
export function transientAllianceReadCondition(
  error: unknown,
): string | undefined {
  if (error instanceof HttpError) {
    if (error.status === 408 || error.status === 429 || error.status >= 500)
      return `HTTP ${error.status}`
  } else if (
    error instanceof TypeError ||
    (error instanceof DOMException && error.name === 'TimeoutError')
  ) {
    return error.name
  }
}
/** Each route owns its last confirmed response and cancels superseded reads. */
export function publicAllianceResource(
  universe: string,
  alliance?: string,
  invitation?: string,
) {
  const store = createStore<State>(() => ({ data: null, error: '' }))
  async function load(signal: AbortSignal) {
    if (!alliance && !invitation) return
    try {
      const data = await readRecruitmentAlliance(
        universe,
        alliance,
        invitation,
        signal,
      )
      if (!signal.aborted)
        store.setState({ data, error: '', condition: undefined })
    } catch (error) {
      if (signal.aborted) return
      const condition = transientAllianceReadCondition(error)
      if (condition && store.getState().data) {
        store.setState({
          condition,
          error:
            'This alliance profile couldn’t be refreshed. Retry to update the profile before taking action.',
        })
      } else {
        store.setState({
          data: null,
          error:
            error instanceof HttpError && error.status === 404
              ? invitation
                ? 'This invitation is no longer available. Ask for a new link or browse other alliances.'
                : 'This alliance is no longer available. Browse other alliances or retry the profile.'
              : 'The alliance profile couldn’t be loaded. Check your connection and try again.',
          condition:
            error instanceof HttpError
              ? `HTTP ${error.status}`
              : error instanceof Error
                ? error.name
                : 'Missing response',
        })
      }
    }
  }
  return { store, load }
}
