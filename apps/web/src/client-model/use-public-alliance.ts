import { useCallback, useEffect, useMemo, useState } from 'react'
import { useStore } from 'zustand'
import { publicAllianceResource } from './public-alliance'
import { usePublicWarRefresh } from './use-public-war-refresh'
export function usePublicAlliance(
  universe: string,
  alliance?: string,
  invitation?: string,
) {
  const resource = useMemo(
    () => publicAllianceResource(universe, alliance, invitation),
    [universe, alliance, invitation],
  )
  const [retry, setRetry] = useState(0)
  const refresh = useCallback(() => setRetry((n) => n + 1), [])
  usePublicWarRefresh(!!(alliance || invitation), refresh)
  useEffect(() => {
    const abort = new AbortController()
    void resource.load(abort.signal)
    return () => abort.abort()
  }, [resource, retry])
  return {
    ...useStore(resource.store),
    operation: invitation ? 'ReadAllianceInvitation' : 'ReadPublicAlliance',
    retry: refresh,
  }
}
