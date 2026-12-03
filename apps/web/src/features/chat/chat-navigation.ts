import { atom } from 'jotai'
import { roomKey, type ChatRoom } from './chat-api'

export type ChatDestination = { room: ChatRoom; label: string } | 'direct'
type NamedRoom = Exclude<ChatDestination, 'direct'>

export const directChatRequest = atom<{
  binding: string
  href: string
  keyboard: boolean
  player: string
  name: string
} | null>(null)

export function chatDestination(
  rooms: NamedRoom[],
  choice: ChatDestination | null,
): ChatDestination {
  if (choice === 'direct') return choice
  if (choice) {
    const accessible = rooms.find(
      (row) => roomKey(row.room) === roomKey(choice.room),
    )
    // A new one-to-one conversation appears in the list after the first send.
    // A lost Alliance or Global room must never redirect a draft to another audience.
    return accessible ?? (choice.room.type === 'Direct' ? choice : 'direct')
  }
  return (
    rooms.find((row) => row.room.type === 'Alliance') ??
    rooms.find((row) => row.room.type === 'Global') ??
    'direct'
  )
}
