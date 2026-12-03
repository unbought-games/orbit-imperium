import { useContext, useEffect, useMemo } from 'react'
import { useStore } from 'zustand'
import { AuthContext } from '../../shell/auth-context'
import type { Coordinator } from '../../client-model/coordinator'
import { bindingKey } from '../../client-model/commands'
import { chatApi } from './chat-api'
import { createChatSession } from './chat-session'
export {
  roomKey,
  type ChatRoom,
  type ChatMessage,
  type ChatRoomSummary,
} from './chat-api'

export function useChat(model: Coordinator) {
  const auth = useContext(AuthContext)
  const csrf =
    auth?.runtime.status === 'authenticated' ? auth.runtime.session.csrf : ''
  const binding = useStore(model.store, (s) => s.binding)
  const scope = binding ? bindingKey(binding) : ''
  const enabled = useStore(model.store, (s) =>
    s.view?.capabilities.some((c) => c.capability === 'LiveChat' && c.enabled),
  )
  const session = useMemo(
    () =>
      createChatSession(
        binding?.player ?? '',
        chatApi(binding!, csrf),
        async () => model.newCommandId(),
      ),
    [model, scope, csrf],
  )
  useEffect(() => {
    if (!enabled || !binding || !csrf) return
    session.start()
    const stop = model.subscribe((s, old) => {
      if (s.chatUpdates !== old.chatUpdates) void session.refresh(true)
      else if (s.chatReconnects !== old.chatReconnects) void session.refresh()
    })
    return () => {
      stop()
      session.stop()
    }
  }, [model, session, enabled, scope, csrf])
  const state = useStore(session.store)
  return {
    ...state,
    select: session.select,
    setDraft: session.setDraft,
    send: session.send,
    markRead: session.markRead,
    retry: session.retry,
  }
}
export type ChatController = ReturnType<typeof useChat>
