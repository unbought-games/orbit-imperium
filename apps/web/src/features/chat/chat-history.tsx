import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { ArrowDown, MessagesSquare } from 'lucide-react'
import { Button } from '../../ui/button'
import { LoadingRegion } from '../../ui/loading-region'
import { EmptyState } from '../../ui/empty-state'
import { PlayerName } from '../player-name'
import { messageDay, messageTime, sameMessageDay } from '../social/presentation'
import { ChatText } from './chat-text'
import type { ChatController } from './use-chat'
import styles from './chat.module.css'

export function ChatHistory({
  chat,
  audience,
  readThrough,
  self,
}: {
  chat: ChatController
  audience: string
  readThrough: string
  self: string
}) {
  const scroller = useRef<HTMLDivElement>(null)
  const follows = useRef(true)
  const [away, setAway] = useState(false)
  const [announce, setAnnounce] = useState(false)
  useEffect(() => {
    if (!chat.loading && !chat.problem) setAnnounce(true)
  }, [chat.loading, chat.problem])
  const openingRead = useRef(readThrough)
  const latest = chat.messages.at(-1)?.sequence
  const firstUnread = chat.messages.find(
    (message) =>
      message.sender !== self &&
      BigInt(message.sequence) > BigInt(openingRead.current),
  )
  const seen = chat.markRead
  function catchUp() {
    const el = scroller.current
    if (!el) return
    follows.current = true
    el.scrollTop = el.scrollHeight
    setAway(false)
    if (latest && !document.hidden) seen(latest)
  }
  useLayoutEffect(() => {
    const el = scroller.current
    if (follows.current && el && latest) {
      el.scrollTop = el.scrollHeight
      if (!document.hidden) seen(latest)
    }
  }, [latest, seen])
  useLayoutEffect(() => {
    const el = scroller.current
    if (!el) return
    // Keep the latest message just above the composer as the keyboard opens.
    const observer = new ResizeObserver(() => {
      if (follows.current) el.scrollTop = el.scrollHeight
    })
    observer.observe(el)
    return () => observer.disconnect()
  }, [])
  useEffect(() => {
    const onVisible = () => {
      if (!document.hidden && latest && follows.current) seen(latest)
    }
    document.addEventListener('visibilitychange', onVisible)
    return () => document.removeEventListener('visibilitychange', onVisible)
  }, [latest, seen])
  return (
    <div className={styles.history}>
      <div
        className={styles.scroll}
        ref={scroller}
        tabIndex={0}
        role="log"
        aria-live={announce && !away ? 'polite' : 'off'}
        aria-relevant="additions"
        aria-label={`${audience} chat history`}
        onScroll={(event) => {
          const el = event.currentTarget
          const bottom = el.scrollHeight - el.clientHeight - el.scrollTop < 8
          follows.current = bottom
          setAway(!bottom)
          if (bottom && latest && !document.hidden) seen(latest)
        }}
      >
        <LoadingRegion
          loading={chat.loading && !chat.messages.length}
          label="Loading conversation"
        >
          {!chat.loading && !chat.problem && !chat.messages.length && (
            <EmptyState
              variant="compact"
              headingLevel={3}
              icon={MessagesSquare}
              title="No messages yet"
              description="Send the first message."
            />
          )}
          <ol className={styles.messages}>
            {chat.messages.map((message, index) => {
              const previous = chat.messages[index - 1]
              const newDay =
                !previous || !sameMessageDay(previous.sent_at, message.sent_at)
              const unread =
                openingRead.current !== '0' && message.id === firstUnread?.id
              const newGroup =
                newDay ||
                unread ||
                previous.sender !== message.sender ||
                message.sent_at - previous.sent_at > 180_000
              return (
                <li
                  key={message.id}
                  className={styles.message}
                  data-new-group={newGroup || undefined}
                >
                  {newDay && (
                    <span className={styles.day}>
                      {messageDay(message.sent_at)}
                    </span>
                  )}
                  {unread && (
                    <span className={styles.unreadLine}>New messages</span>
                  )}
                  {newGroup && (
                    <div className={styles.byline}>
                      <span
                        className={styles.sender}
                        data-own={message.sender === self || undefined}
                      >
                        <PlayerName
                          openDossier
                          player={message.sender}
                          fallback={message.sender_name}
                        />
                      </span>
                      <time
                        dateTime={new Date(message.sent_at).toISOString()}
                        title={`${messageDay(message.sent_at)} · ${messageTime(message.sent_at)}`}
                      >
                        {messageTime(message.sent_at)}
                      </time>
                    </div>
                  )}
                  <div className={styles.body}>
                    <ChatText text={message.body} />
                  </div>
                </li>
              )
            })}
          </ol>
        </LoadingRegion>
      </div>
      {away && (
        <Button
          className={styles.latest}
          type="button"
          size="small"
          variant="secondary"
          onClick={catchUp}
        >
          <ArrowDown size={16} aria-hidden="true" />
          Latest messages
        </Button>
      )}
    </div>
  )
}
