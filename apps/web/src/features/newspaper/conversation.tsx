import { useLayoutEffect, useRef, useState } from 'react'
import { Send } from 'lucide-react'
import { Button } from '../../ui/button'
import { Timestamp } from '../../ui/timestamp'
import { MailLetter } from '../social/mail-letter'
import { useMailSession } from '../social/social-session'
import { PressLink, PressProblem } from './controls'
import { revealComposer } from './composer-focus'
import { responseAction, type Correspondence } from './correspondence'
import { usePressAction } from './data'
import { staffPortrait } from './staff-portrait'
import compose from '../social/social.module.css'
import styles from './conversation.module.css'

type Props = { notice: Correspondence; refresh: () => void }

export function ConversationHeading({
  notice,
  label,
}: {
  notice: Correspondence
  label: string
}) {
  if (
    !notice.from_player ||
    !notice.author_id ||
    notice.replies.some((item) => item.from_writer)
  )
    return label
  return (
    <PressLink
      className={styles.contact}
      search={{ section: 'author', author: notice.author_id }}
    >
      {staffPortrait(notice.byline)}
      {notice.byline}
    </PressLink>
  )
}

function History({ notice }: Pick<Props, 'notice'>) {
  const { byline, author_id, clipping } = notice
  const author = author_id ? (
    <PressLink
      className={styles.byline}
      search={{ section: 'author', author: author_id }}
    >
      {byline}
    </PressLink>
  ) : (
    byline
  )
  const messages = [
    {
      id: notice.id,
      sent_at: notice.created_at,
      body: notice.question,
      personal: notice.personal,
      from_writer: !notice.from_player,
    },
    ...notice.replies,
  ]
  return (
    <>
      {messages.map((message) => (
        <MailLetter
          key={message.id}
          author={message.from_writer ? author : 'You'}
          sender={message.from_writer ? byline : 'You'}
          portrait={message.from_writer ? staffPortrait(byline) : null}
          own={!message.from_writer}
          recipient={
            message.from_writer
              ? message.id === notice.id
                ? 'you'
                : message.personal
                  ? 'you · Personal note'
                  : 'you · Request for comment'
              : byline + (message.personal ? ' · Personal' : ' · On the record')
          }
          at={message.sent_at}
          body={message.body}
          label={message.from_writer ? byline : 'Your reply'}
        />
      ))}
      <div className={styles.context}>
        {clipping && (
          <PressLink search={{ section: 'article', clipping }}>
            Read related clipping
          </PressLink>
        )}
        <span className={styles.deadline}>
          Press time <Timestamp value={notice.deadline} defaultView="local" />
        </span>
        <span>Late replies can inform a follow-up.</span>
      </div>
    </>
  )
}

function ContactPreferences({
  notice,
  refresh,
  onDecline,
  action,
  disabled,
}: Props & {
  onDecline: () => void
  action: ReturnType<typeof usePressAction>
  disabled: boolean
}) {
  const [declining, setDeclining] = useState(false)
  const { muted, declined, interview } = notice
  const mute = async () => {
    setDeclining(false)
    if (await action.send({ type: 'MutePress', muted: !muted })) refresh()
  }
  const decline = async () => {
    setDeclining(true)
    if (await action.send({ type: 'Decline', interview })) {
      onDecline()
      refresh()
    }
  }
  return (
    <>
      <div className={styles.actions}>
        {!declined && (
          <Button
            size="small"
            variant="ghost"
            disabled={disabled}
            onClick={decline}
          >
            Decline
          </Button>
        )}
        <Button size="small" variant="ghost" disabled={disabled} onClick={mute}>
          {muted ? 'Unmute reporters' : 'Mute all reporters'}
        </Button>
      </div>
      {muted && (
        <p className={styles.muted} role="status">
          Reporters are muted. You’ll still receive edition and clipping
          notices.
        </p>
      )}
      {action.error ? (
        <PressProblem
          operation={
            declining ? 'Decline conversation' : 'Change reporter mute'
          }
          message={
            declining
              ? 'We couldn’t confirm your decline. Try again.'
              : 'We couldn’t confirm your mute setting. Try again.'
          }
          error={action.error}
          retry={declining ? decline : mute}
        />
      ) : null}
    </>
  )
}

function Reply({
  notice,
  refresh,
  action,
  disabled,
}: Props & { action: ReturnType<typeof usePressAction>; disabled: boolean }) {
  const { drafts } = useMailSession()
  const legacy = notice.muted === undefined
  const key = (legacy ? 'legacy-press/' : 'press/') + notice.id
  const text = drafts.get(key)
  const [permission, setPermission] = useState(false)
  const onRecord = legacy || permission
  const [sent, setSent] = useState(false)
  const input = useRef<HTMLTextAreaElement>(null)
  const region = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    if (action.error) revealComposer(region.current)
  }, [action.error])
  const send = async () => {
    if (disabled || !text.trim()) return
    if (await action.send(responseAction(notice, text, onRecord))) {
      drafts.set(key, '')
      setPermission(false)
      setSent(true)
      refresh()
      input.current?.focus()
    }
  }
  return (
    <div className={styles.reply} ref={region}>
      {sent && (
        <p className={styles.muted} role="status">
          Reply delivered to {notice.byline}.
        </p>
      )}
      {action.error ? (
        <PressProblem
          operation="Send reporter reply"
          error={action.error}
          message="Delivery wasn’t confirmed. Your reply is here to retry."
        />
      ) : null}
      <form
        className={[compose.composer, styles.composer].join(' ')}
        onSubmit={(event) => {
          event.preventDefault()
          void send()
        }}
      >
        <label htmlFor="press-interview-reply">
          {legacy ? 'Reply on the record' : 'Reply to ' + notice.byline}
        </label>
        <textarea
          ref={input}
          onFocus={(event) => revealComposer(event.currentTarget.form)}
          id="press-interview-reply"
          rows={3}
          maxLength={4000}
          aria-describedby="press-interview-terms"
          readOnly={action.busy}
          value={text}
          onChange={(event) => {
            drafts.set(key, event.target.value)
            setSent(false)
          }}
        />
        {!legacy && (
          <label className={styles.permission}>
            <input
              type="checkbox"
              checked={onRecord}
              disabled={action.busy}
              onChange={(event) => setPermission(event.target.checked)}
            />
            Let the paper quote me by name
          </label>
        )}
        <div className={[compose.composerFooter, styles.footer].join(' ')}>
          <small id="press-interview-terms" aria-live="polite">
            {onRecord
              ? 'This reply may appear in print.'
              : 'Your reply stays out of print.'}
          </small>
          <Button
            type="submit"
            size="small"
            disabled={disabled || !text.trim()}
          >
            <Send aria-hidden="true" size={16} />{' '}
            {legacy
              ? 'Send reply'
              : onRecord
                ? 'Send on the record'
                : 'Send personal reply'}
          </Button>
        </div>
      </form>
    </div>
  )
}

export function Conversation({
  notice,
  refresh,
  refreshing,
}: Props & { refreshing: boolean }) {
  const preferences = usePressAction()
  const reply = usePressAction()
  const disabled = preferences.busy || reply.busy || refreshing
  const [reopened, setReopened] = useState(false)
  return (
    <>
      <History notice={notice} />
      {notice.declined && !reopened ? (
        <div className={styles.actions}>
          <span role="status">You declined this conversation.</span>
          <Button
            size="small"
            variant="secondary"
            onClick={() => setReopened(true)}
          >
            Reply anyway
          </Button>
        </div>
      ) : (
        <Reply
          notice={notice}
          refresh={refresh}
          action={reply}
          disabled={disabled}
        />
      )}
      {notice.muted !== undefined && (
        <ContactPreferences
          action={preferences}
          disabled={disabled}
          notice={notice}
          refresh={refresh}
          onDecline={() => setReopened(false)}
        />
      )}
    </>
  )
}
