import { useEffect } from 'react'
import { useStore } from 'zustand'
import { useMailSession } from './social-session'
export function useSocial(player: string | undefined) {
  const { controller, drafts } = useMailSession()
  const state = useStore(controller.store)
  useEffect(() => {
    return () => {
      void controller.open(null)
    }
  }, [controller])
  useEffect(() => {
    void controller.open(player ?? null)
  }, [controller, player])
  useEffect(() => {
    const refresh = () => {
      if (
        !document.hidden &&
        !controller.store.getState().busy &&
        !controller.store.getState().pending
      ) {
        if (player) void controller.history('newer')
        else void controller.pollList()
      }
    }
    const timer = setInterval(refresh, 5000)
    window.addEventListener('focus', refresh)
    return () => {
      clearInterval(timer)
      window.removeEventListener('focus', refresh)
    }
  }, [controller, player])
  return { controller, state, drafts }
}
