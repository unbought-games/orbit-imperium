import { useContext, useEffect, useState } from 'react'
import { currentServerTime } from '../../client-model/game-projection'
import type { GameState } from '../../client-model/game-store'
import { bindingKey } from '../../client-model/commands'
import { AuthContext } from '../../shell/auth-context'
import { readSignalBeat } from './opening-api'
import { orbHintWindow } from './orb-hints'

export function useOrbHint(state: GameState, available: boolean) {
  const auth = useContext(AuthContext)
  const csrf =
    auth?.runtime.status === 'authenticated' ? auth.runtime.session.csrf : ''
  const binding = state.binding
  const transmission =
    available &&
    state.ready &&
    state.foreground &&
    state.online &&
    !state.stale &&
    binding &&
    state.view?.protocol === 4 &&
    state.settings?.systems_per_galaxy === 100
      ? orbHintWindow(currentServerTime(state), binding.player)
      : null
  const slot = transmission?.slot
  const scope = binding ? bindingKey(binding) : ''
  const id = slot === undefined ? null : scope + ':' + slot
  const [confirmed, setConfirmed] = useState<string | null>(null)

  useEffect(() => {
    if (!id || !binding || !csrf || document.hidden) {
      setConfirmed(null)
      return
    }
    let live = true
    const key = 'orbit.s001.orb-hint:' + scope
    const check = async () => {
      try {
        if (localStorage.getItem(key) === id) return
      } catch {
        /* The server-clock window also bounds the clue without storage. */
      }
      try {
        const active = await readSignalBeat(binding, csrf)
        if (!live || document.hidden || !active) return
        setConfirmed(id)
        try {
          localStorage.setItem(key, id)
        } catch {
          /* Storage is optional. */
        }
      } catch {
        /* Wait for the next transmission if status is unavailable. */
      }
    }
    void check()
    return () => {
      live = false
    }
  }, [id, scope, binding, csrf])

  return id && confirmed === id ? transmission?.text : undefined
}
