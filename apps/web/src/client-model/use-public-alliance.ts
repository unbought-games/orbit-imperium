import { useCallback, useEffect, useState } from 'react'
import { createStore } from 'zustand/vanilla'
import { useStore } from 'zustand'
import type { components } from '../contracts'
import { readRecruitmentAlliance } from '../adapters/alliances'
import { usePublicWarRefresh } from './use-public-war-refresh'
export function usePublicAlliance(
  universe: string,
  alliance?: string,
  invitation?: string,
) {
  const [store] = useState(() =>
    createStore<{
      data: components['schemas']['PublicAlliance'] | null
      error: string
    }>(() => ({ data: null, error: '' })),
  )
  const [retry, setRetry] = useState(0)
  const refresh = useCallback(() => setRetry((n) => n + 1), [])
  usePublicWarRefresh(!!(alliance || invitation), refresh)
  useEffect(() => {
    store.setState({ data: null, error: '' })
  }, [store, universe, alliance, invitation])
  useEffect(() => {
    const abort = new AbortController()
    if (alliance || invitation)
      void readRecruitmentAlliance(universe, alliance, invitation, abort.signal)
        .then((data) => {
          if (!abort.signal.aborted) store.setState({ data, error: '' })
        })
        .catch((error: unknown) => {
          if (!abort.signal.aborted)
            store.setState({
              error:
                error instanceof Error
                  ? error.message
                  : 'Alliance unavailable.',
            })
        })
    return () => abort.abort()
  }, [store, universe, alliance, invitation, retry])
  return { ...useStore(store), retry: refresh }
}
