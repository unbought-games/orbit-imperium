import { atom } from 'jotai'
import { roomKey, type ChatRoom, type ChatRoomSummary } from './chat-api'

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

export function chatAudienceOptions(
  rooms: ReadonlyArray<Pick<ChatRoomSummary, 'room' | 'unread'>>,
) {
  return (['Global', 'Alliance', 'Direct'] as const)
    .filter(
      (kind) =>
        kind === 'Direct' || rooms.some((row) => row.room.type === kind),
    )
    .map((kind) => {
      const unread = rooms.reduce(
        (n, row) => n + (row.room.type === kind ? row.unread : 0),
        0,
      )
      const label = kind === 'Direct' ? 'Direct\u00a0Messages' : kind
      return {
        value: kind,
        label: unread
          ? `${label} ·\u00a0${unread > 99 ? '99+' : unread}`
          : label,
      }
    })
}
