import { useEffect } from 'react'
import { useStore } from 'zustand'
import { useMailSession } from './social-session'
import { useGameSession } from '../../shell/session-context'
import { watchIntelligenceScope } from '../command-hud/intelligence-refresh'
import { watchRecoveredMutations } from '../../client-model/bound-command-recovery'
export function useSocial(player: string | undefined) {
  const { model } = useGameSession()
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
    const stop = watchIntelligenceScope(model.store, refresh)
    const stopRecovery = watchRecoveredMutations(model.store, 'social', () => {
      // Recovery can settle while a newer send is pending. Reads preserve its draft.
      if (player) void controller.history('newer')
      else void controller.refreshList()
    })
    const stopAllianceRecovery = watchRecoveredMutations(
      model.store,
      'alliance',
      () => {
        void controller.loadAlliance()
        if (!player) void controller.refreshList()
      },
    )
    const timer = setInterval(refresh, 120_000)
    window.addEventListener('focus', refresh)
    return () => {
      stop()
      stopRecovery()
      stopAllianceRecovery()
      clearInterval(timer)
      window.removeEventListener('focus', refresh)
    }
  }, [controller, model, player])
  return { controller, state, drafts }
}
