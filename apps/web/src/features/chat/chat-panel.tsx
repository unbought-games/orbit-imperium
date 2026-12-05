import { useStore } from 'zustand'
import { activeGameplayBanUntil } from '../../client-model/game-projection'
import { gameplayBanMessage } from '../../client-model/gameplay-ban'
import { useState, useRef, useLayoutEffect } from 'react'
import { PlayerPicker } from '../social/player-picker'
import {
  ChevronLeft,
  ChevronRight,
  MessagesSquare,
  Send,
  SquarePen,
} from 'lucide-react'
import type { Coordinator } from '../../client-model/coordinator'
import { Button } from '../../ui/button'
import { EmptyState } from '../../ui/empty-state'
import { LoadingRegion } from '../../ui/loading-region'
import { SegmentedControl } from '../../ui/segmented-control'
import { Textarea } from '../../ui/form'
import { PlayerName } from '../player-name'
import { MailProblem } from '../social/mail-problem'
import type { HudChat } from './use-hud-chat'
import { roomKey, type ChatRoom } from './use-chat'
import { ChatDraftLinkHint, chatSnippet } from './chat-text'
import { chatAudienceOptions } from './chat-navigation'
import { ChatHistory } from './chat-history'
import { useGameSession } from '../../shell/session-context'
import styles from './chat.module.css'

const problemCopy = {
  send: 'Your message couldn’t be sent. Try sending it again.',
  history: 'Couldn’t get the latest messages. Try again.',
  rooms: 'Chat couldn’t be loaded. Try again.',
  read: 'Your reading position couldn’t be saved. Try again.',
}

function DirectList({ panel }: { panel: HudChat }) {
  const { universeName, model, view } = useGameSession()
  const [finding, setFinding] = useState(false)
  const input = useRef<HTMLInputElement>(null)
  const rooms = panel.chat.rooms.filter((row) => row.room.type === 'Direct')
  if (finding)
    return (
      <div className={styles.directList}>
        <Button
          type="button"
          size="small"
          variant="ghost"
          onClick={() => setFinding(false)}
        >
          <ChevronLeft size={16} aria-hidden="true" />
          Conversations
        </Button>
        <PlayerPicker
          model={model}
          self={view.binding.player}
          input={input}
          errorSite="CHAT-DIRECT-RECIPIENTS"
          select={(player, label, keyboard) =>
            panel.choose({ room: { type: 'Direct', player }, label }, keyboard)
          }
        />
      </div>
    )
  const start = (
    <Button
      type="button"
      variant="secondary"
      size="small"
      onClick={() => setFinding(true)}
    >
      <SquarePen size={16} aria-hidden="true" />
      New chat
    </Button>
  )
  return (
    <div className={styles.directList}>
      {rooms.length > 0 && <div className={styles.directActions}>{start}</div>}
      <LoadingRegion
        loading={panel.chat.loading && !rooms.length}
        label="Loading conversations"
      >
        {rooms.map(
          (row) =>
            row.room.type === 'Direct' && (
              <button
                type="button"
                className={styles.directRow}
                key={roomKey(row.room)}
                onClick={(event) => panel.choose(row, event.detail === 0)}
              >
                <span className={styles.directText}>
                  <strong>
                    <PlayerName
                      player={row.room.player}
                      fallback={row.label}
                      interactive={false}
                      linkAlliance={false}
                    />
                  </strong>
                  {row.latest && (
                    <small>
                      {chatSnippet(
                        row.latest.body,
                        universeName,
                        view.binding.universe,
                      )}
                    </small>
                  )}
                </span>
                {!!row.unread && (
                  <span
                    className={styles.rowUnread}
                    aria-label={`${row.unread} unread messages`}
                  >
                    {row.unread}
                  </span>
                )}
                <ChevronRight size={16} aria-hidden="true" />
              </button>
            ),
        )}
        {!rooms.length && !panel.chat.problem && !panel.chat.loading && (
          <EmptyState
            icon={MessagesSquare}
            title="No conversations yet"
            headingLevel={3}
            actions={start}
            variant="compact"
          />
        )}
      </LoadingRegion>
    </div>
  )
}

export function ChatPanel({
  panel,
  model,
}: {
  panel: HudChat
  model: Coordinator
}) {
  const { chat, destination } = panel
  const selected = destination && destination !== 'direct' ? destination : null
  const room = selected?.room
  const value = room?.type ?? 'Direct'
  const active = room && chat.room && roomKey(chat.room) === roomKey(room)
  const banned = useStore(
    model.store,
    (state) => activeGameplayBanUntil(state) !== null,
  )
  const composer = useRef<HTMLTextAreaElement>(null)
  const peer = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => {
    const handoff = panel.pendingFocus.current
    if (!handoff || !active || !room || handoff.room !== roomKey(room)) return
    panel.pendingFocus.current = null
    const target = handoff.keyboard ? composer.current : peer.current
    target?.focus({ preventScroll: true })
  })
  const rooms = chat.rooms
  const audience = selected?.label ?? ''
  const hint =
    room?.type === 'Global' ? 'Message Global' : `Message ${audience}`
  function changeTab(kind: ChatRoom['type']) {
    const target =
      kind === 'Direct'
        ? undefined
        : rooms.find((row) => row.room.type === kind)
    panel.choose(target ?? 'direct')
  }
  const tooLong = Array.from(chat.draft).length > 1000
  const canSend =
    !banned &&
    active &&
    !chat.sending &&
    !chat.loading &&
    !tooLong &&
    chat.draft.trim().length > 0
  return (
    <section className={styles.panel} aria-label="Chat rooms">
      <div className={styles.tabs}>
        <SegmentedControl
          label="Chat audience"
          value={value}
          onChange={changeTab}
          options={chatAudienceOptions(rooms)}
        />
      </div>
      {chat.problem && (
        <MailProblem
          message={
            chat.problem.detail === 'ActorBanned'
              ? gameplayBanMessage
              : problemCopy[chat.problem.operation]
          }
          site={`chat.${chat.problem.operation}`}
          operation={`Chat ${chat.problem.operation}`}
          condition={chat.problem.detail}
          retry={chat.retry}
        />
      )}
      {destination === 'direct' || !selected || !room ? (
        <DirectList panel={panel} />
      ) : (
        <>
          {room.type === 'Direct' && (
            <Button
              type="button"
              variant="ghost"
              size="small"
              ref={peer}
              className={styles.peer}
              onClick={() => panel.choose('direct')}
            >
              <ChevronLeft size={16} aria-hidden="true" />
              <span>{audience}</span>
              <span className={styles.srOnly}> · Back to conversations</span>
            </Button>
          )}
          {active ? (
            <ChatHistory
              key={roomKey(room)}
              chat={chat}
              audience={audience}
              readThrough={
                rooms.find((row) => roomKey(row.room) === roomKey(room))
                  ?.read_through ?? '0'
              }
              self={model.binding!.player}
            />
          ) : (
            <div className={styles.history} aria-busy="true" />
          )}
          <form
            className={styles.composer}
            onSubmit={(event) => {
              event.preventDefault()
              if (canSend) void chat.send()
            }}
          >
            {active && !banned && (
              <ChatDraftLinkHint
                text={chat.draft}
                model={model}
                setDraft={(text) => {
                  chat.setDraft(text)
                  // The sharing dialog and its private-link opener both unmount.
                  requestAnimationFrame(() =>
                    composer.current?.focus({ preventScroll: true }),
                  )
                }}
              />
            )}
            {tooLong && (
              <span role="status" className={styles.limit}>
                Shorten your message to 1,000 characters.
              </span>
            )}
            <div className={styles.composeRow}>
              <Textarea
                ref={composer}
                aria-label={hint}
                rows={1}
                placeholder={
                  banned ? 'Messaging paused during gameplay ban' : hint
                }
                value={active ? chat.draft : ''}
                disabled={!active || banned}
                onChange={(event) => chat.setDraft(event.target.value)}
                onKeyDown={(event) => {
                  if (
                    event.key === 'Enter' &&
                    !event.shiftKey &&
                    !event.nativeEvent.isComposing &&
                    event.nativeEvent.keyCode !== 229
                  ) {
                    event.preventDefault()
                    event.currentTarget.form?.requestSubmit()
                  }
                }}
              />
              <Button
                type="submit"
                size="icon"
                aria-label={
                  chat.sending ? 'Sending chat message' : 'Send chat message'
                }
                title="Send chat message"
                disabled={!canSend}
              >
                <Send size={16} aria-hidden="true" />
              </Button>
            </div>
          </form>
        </>
      )}
    </section>
  )
}
