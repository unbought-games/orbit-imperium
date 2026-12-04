import { useEffect, useRef, useState } from 'react'
import { Reply } from 'lucide-react'
import { useDesktopNavigation } from '../../shell/use-desktop-navigation'
import { Button } from '../../ui/button'
import type { SocialController, SocialView } from '../../client-model/social'
import { PlayerName } from '../player-name'
import { Composer } from './composer'
import { ThreadActions } from './thread-actions'
import { ConversationHistory } from './conversation-history'
import { ReaderBack, ReaderHeading } from './mail-letter'
import type { useMessageDrafts } from './use-message-drafts'
import styles from './mail-reader.module.css'

export function DirectReader({
  controller,
  state,
  history,
  self,
  back,
  backLabel,
  drafts,
  compose,
  banned = false,
}: {
  controller: SocialController
  state: ReturnType<SocialController['store']['getState']>
  history: SocialView
  self: string
  back: () => void
  backLabel: string
  drafts: ReturnType<typeof useMessageDrafts>
  compose: boolean
  banned?: boolean
}) {
  const inlineActions = useDesktopNavigation()
  const contact = history.contact!
  const name = (
    <PlayerName
      player={contact.player}
      fallback={contact.username}
      showBotLabel={false}
    />
  )
  const latest = history.messages.at(-1)
  const draft = drafts.get(contact.player)
  const [replying, setReplying] = useState(compose || !!draft)
  const previousReceipt = useRef(state.completed)
  useEffect(() => {
    const completed = state.completed
    if (
      previousReceipt.current !== completed &&
      completed?.action.type === 'Send' &&
      completed.action.player === contact.player
    )
      setReplying(false)
    previousReceipt.current = completed
  }, [state.completed, contact.player])
  const busy = state.busy || !!state.pending
  return (
    <section className={styles.thread} aria-label="Conversation">
      <ReaderHeading
        title={name}
        back={<ReaderBack onClick={back} label={backLabel} />}
        actions={
          <ThreadActions
            inline={inlineActions}
            contactsDisabled={banned}
            contact={contact}
            self={self}
            run={(a) => controller.run(a)}
            busy={busy}
            hide={
              latest
                ? async () => {
                    if (
                      await controller.run({
                        type: 'Hide',
                        player: contact.player,
                        message: latest.id,
                      })
                    )
                      back()
                  }
                : undefined
            }
          />
        }
      />
      <div role="group" aria-label="Message history">
        {history.next_cursor && (
          <Button
            variant="ghost"
            size="small"
            disabled={
              state.olderRequested ||
              state.historyRequest === 'older' ||
              state.historyRequest === 'latest'
            }
            onClick={() => void controller.history('older')}
          >
            Load older messages
          </Button>
        )}
        {latest && (
          <ConversationHistory
            messages={history.messages}
            contact={contact}
            self={self}
          />
        )}
        {!latest && <p className={styles.start}>Start your conversation.</p>}
      </div>
      {banned ? (
        <p className={styles.notice}>
          Messaging is paused during your gameplay ban.
        </p>
      ) : contact.blocked ? (
        <p className={styles.notice}>
          This player is blocked. Unblock them to send messages.
        </p>
      ) : replying || !!draft || !latest ? (
        <div className={styles.replyForm}>
          <Composer
            kind="Send"
            target={contact.player}
            name={contact.username}
            busy={busy}
            run={(a) => controller.run(a)}
            body={draft}
            setBody={(text) => drafts.set(contact.player, text)}
            focusOnMount={replying || compose}
          />
        </div>
      ) : (
        <Button
          variant="secondary"
          size="small"
          className={styles.reply}
          onClick={() => setReplying(true)}
        >
          <Reply size={16} />
          Reply
        </Button>
      )}
    </section>
  )
}
