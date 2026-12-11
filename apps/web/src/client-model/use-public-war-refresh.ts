import { useEffect } from 'react'

/** Neutral observers do not receive either alliance's membership invalidations. */
export function usePublicWarRefresh(enabled: boolean, refresh: () => void) {
  useEffect(() => {
    if (!enabled) return
    const whenVisible = () => {
      if (!document.hidden) refresh()
    }
    const interval = window.setInterval(whenVisible, 60_000)
    document.addEventListener('visibilitychange', whenVisible)
    return () => {
      window.clearInterval(interval)
      document.removeEventListener('visibilitychange', whenVisible)
    }
  }, [enabled, refresh])
}
