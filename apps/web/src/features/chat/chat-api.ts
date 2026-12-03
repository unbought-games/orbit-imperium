import type { components } from '../../contracts'
import { sameBinding, type Binding } from '../../client-model/commands'
import { decodeResponse } from '../../client-model/schema'
import { commandId } from '../../adapters/command-id'
import { request } from '../../adapters/http'
import { universeApi } from '../../adapters/api-path'

type S = components['schemas']
export type ChatRoom = S['ChatRoom']
export type ChatMessage = S['ChatMessage']
export type ChatRoomSummary = S['ChatRoomSummary']
export type ChatView = S['ChatView']
export type ChatAction = S['ChatAction']
export function roomKey(room: ChatRoom) {
  if (room.type === 'Direct') return 'direct/' + room.player
  if (room.type === 'Alliance') return 'alliance/' + room.alliance
  return 'global'
}
export function chatApi(binding: Binding, csrf: string) {
  const path = () => universeApi(binding.universe) + '/chat'
  const context = () => ({ binding, request_id: commandId(crypto) })
  return {
    async query(room: ChatRoom | null) {
      const ctx = context()
      const query = room ? { type: 'History', room } : { type: 'Rooms' }
      const view = decodeResponse<ChatView>(
        'ChatView',
        await request(path() + '/query', 'POST', { context: ctx, query }, csrf),
      )
      if (
        !sameBinding(binding, view.binding) ||
        ctx.request_id !== view.request_id
      )
        throw Error('Chat query response did not match the request.')
      return view
    },
    async command(action: ChatAction, id: string) {
      const result = decodeResponse<{ command_id: string }>(
        'ChatCommandResult',
        await request(
          path() + '/commands',
          'POST',
          { context: context(), command_id: id, action },
          csrf,
        ),
      )
      if (result.command_id !== id)
        throw Error('Chat command response ID mismatch.')
    },
  }
}
