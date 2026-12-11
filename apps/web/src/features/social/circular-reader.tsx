import { useEffect, useRef, useState, useCallback } from 'react'
import { Reply } from 'lucide-react'
import { Button } from '../../ui/button'
import type { SocialController, SocialView } from '../../client-model/social'
import { PlayerName } from '../player-name'
import { MailProblem, mailCondition } from './mail-problem'
import { MailLetter, ReaderHeading, ReaderBack } from './mail-letter'
import styles from './mail-reader.module.css'

export function CircularReader({
  item,
  controller,
  back,
  backLabel,
  self,
  reply,
  banned,
}: {
  item: SocialView['circulars'][number]
  controller: SocialController
  back: () => void
  backLabel: string
  banned?: boolean
  self: string
  reply: (player: string) => void
}) {
  const sender = item.automated ? undefined : item.sender
  const attempted = useRef(false)
  const [error, setError] = useState('')
  const acknowledge = useCallback(async () => {
    if (attempted.current || item.read || document.hidden) return
    attempted.current = true
    setError('')
    try {
      await controller.markCircularRead(item.id)
    } catch (cause) {
      setError(mailCondition(cause))
    }
  }, [controller, item.id, item.read])
  useEffect(() => {
    void acknowledge()
    document.addEventListener('visibilitychange', acknowledge)
    return () => document.removeEventListener('visibilitychange', acknowledge)
  }, [acknowledge])
  return (
    <section className={styles.reader} aria-label="Alliance circular">
      <ReaderHeading
        title={item.alliance_name}
        back={<ReaderBack onClick={back} label={backLabel} />}
      />
      {error && (
        <MailProblem
          message="Your circular opened, but its read status couldn’t be saved."
          site="MAIL-CIRCULAR-READ"
          operation="Mark opened circular as read"
          condition={error}
          retry={() => {
            attempted.current = false
            void acknowledge()
          }}
        />
      )}
      <MailLetter
        own={sender === self}
        sender={sender === self ? 'You' : item.sender_name}
        author={
          !sender ? (
            item.sender_name
          ) : sender === self ? (
            'You'
          ) : (
            <PlayerName
              player={sender}
              fallback={item.sender_name}
              showBotLabel={false}
            />
          )
        }
        recipient={`all members of [${item.alliance_tag}]`}
        at={item.sent_at}
        body={item.body}
        label={`Circular from ${item.sender_name}`}
      />
      {!banned && sender && sender !== self && (
        <Button
          variant="secondary"
          size="small"
          className={styles.reply}
          onClick={() => reply(sender)}
        >
          <Reply size={16} />
          Reply privately
        </Button>
      )}
    </section>
  )
}
