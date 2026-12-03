import { useAtom } from 'jotai'
import { useEffect, useRef, useState } from 'react'
import { bindingKey } from '../../client-model/commands'
import type { Coordinator } from '../../client-model/coordinator'
import type { CommandHudState } from '../command-hud/use-command-hud'
import {
  chatDestination,
  directChatRequest,
  type ChatDestination,
} from './chat-navigation'
import { roomKey, useChat } from './use-chat'

export function useHudChat(
  model: Coordinator,
  hud: CommandHudState,
  enabled: boolean,
) {
  const chat = useChat(model)
  const [request, setRequest] = useAtom(directChatRequest)
  const [choice, setChoice] = useState<ChatDestination | null>(null)
  const destination = chatDestination(chat.rooms, choice)
  const pendingFocus = useRef<{ room: string; keyboard: boolean } | null>(null)
  function choose(next: ChatDestination, keyboard?: boolean) {
    pendingFocus.current =
      next !== 'direct' && keyboard !== undefined
        ? { room: roomKey(next.room), keyboard }
        : null
    setChoice(next === 'direct' ? next : { room: next.room, label: next.label })
  }
  const room = destination && destination !== 'direct' ? destination.room : null
  const current = chat.room && roomKey(chat.room)
  const selected = enabled && hud.selection === 'chat' ? room : null
  const wanted = selected && roomKey(selected)
  useEffect(() => {
    if (selected && !choice && destination !== 'direct') choose(destination)
    if (wanted !== current) chat.select(selected)
  }, [wanted, current, selected, chat.select, choice, destination])
  useEffect(() => {
    if (!request) return
    setRequest(null)
    if (
      !enabled ||
      !model.binding ||
      request.binding !== bindingKey(model.binding) ||
      request.href !== window.location.href
    )
      return
    choose(
      {
        room: { type: 'Direct', player: request.player },
        label: request.name,
      },
      request.keyboard,
    )
    hud.select('chat')
  }, [request, enabled, model, hud.select, setRequest])
  function open(next?: ChatDestination) {
    if (next) choose(next)
    hud.select('chat')
  }
  return {
    chat,
    pendingFocus,
    destination,
    choose,
    open,
    unread: chat.rooms.reduce((sum, row) => sum + row.unread, 0),
  }
}
export type HudChat = ReturnType<typeof useHudChat>
