import { useAtomValue } from 'jotai'
import { signalPhase } from '../opening/signal'
import { useGameSession } from '../../shell/session-context'
import { MessageCircle } from 'lucide-react'
import { chatSnippet } from './chat-text'
import type { HudChat } from './use-hud-chat'
import { roomKey } from './use-chat'
import styles from './chat.module.css'

export function ChatPreview({
  panel,
  universe,
  hideSnippet,
}: {
  panel: HudChat
  universe: string
  hideSnippet: boolean
}) {
  const { view } = useGameSession()
  const observing = useAtomValue(signalPhase) !== null
  const { chat, unread } = panel
  const preview = hideSnippet ? null : chat.preview
  if (!unread && !preview) return null
  const room =
    preview &&
    chat.rooms.find((row) => roomKey(row.room) === roomKey(preview.room))
  const direct = preview?.room.type === 'Direct'
  const text =
    preview &&
    (direct
      ? 'sent you a chat'
      : chatSnippet(preview.message.body, universe, view.binding.universe))
  return (
    <button
      type="button"
      className={styles.preview}
      data-observing={
        (observing && preview?.room.type === 'Global') || undefined
      }
      aria-haspopup="dialog"
      aria-label={
        preview
          ? `Open ${preview.room.type} chat. ${preview.message.sender_name} ${text}. ${unread} unread chat messages`
          : `Open chat, ${unread} unread chat messages`
      }
      onClick={() =>
        panel.open(
          preview
            ? {
                room: preview.room,
                label: room?.label ?? preview.message.sender_name,
              }
            : undefined,
        )
      }
    >
      <span className={styles.previewCount}>
        <MessageCircle size={14} aria-hidden="true" />
        {unread > 0 && (unread > 99 ? '99+' : unread)}
      </span>
      {preview && (
        <span className={styles.snippet}>
          <span className={styles.roomTag} data-room={preview.room.type}>
            {preview.room.type}
          </span>
          {' · '}
          {preview.message.sender_name}
          {direct ? ' ' : ' · '}
          {text}
        </span>
      )}
    </button>
  )
}
