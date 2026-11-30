import { useCallback, useEffect, useRef, useState } from 'react'
import { useStore } from 'zustand'
import { Archive, Inbox, Send } from 'lucide-react'
import { Button, ButtonLink } from '../../ui/button'
import { LoadingRegion } from '../../ui/loading-region'
import { Timestamp } from '../../ui/timestamp'
import { useGameScreen } from '../../shell/screen-context'
import { routeTarget } from '../../shell/route-target'
import { MailLetter, ReaderBack, ReaderHeading } from '../social/mail-letter'
import { MailProblem, mailCondition } from '../social/mail-problem'
import { useNoticeCommand } from '../social/use-notice-command'
import { useMailSession } from '../social/social-session'
import { usePressAction, useRead } from './data'
import { PressProblem } from './controls'
import type { Notice } from './model'
import styles from '../social/mail-reader.module.css'
import compose from '../social/social.module.css'
import newspaper from './newspaper.module.css'

function InterviewReply({
  notice,
  refresh,
}: {
  notice: Extract<Notice, { type: 'Interview' }>
  refresh: () => void
}) {
  const { drafts } = useMailSession()
  const key = 'press/' + notice.id
  const text = drafts.get(key)
  const action = usePressAction()
  const [sent, setSent] = useState(false)
  return (
    <>
      <p className={styles.notice}>
        Filing deadline ·{' '}
        <Timestamp value={notice.deadline} defaultView="local" />
      </p>
      {notice.replies.map((reply) => (
        <MailLetter
          key={reply.id}
          author="You"
          sender="You"
          own
          recipient={notice.byline}
          at={reply.sent_at}
          body={reply.body}
          label="Your reply"
        />
      ))}
      <form
        className={compose.composer}
        onSubmit={async (event) => {
          event.preventDefault()
          if (
            text.trim() &&
            (await action.send({
              type: 'Reply',
              interview: notice.interview,
              body: text,
            }))
          ) {
            drafts.set(key, '')
            setSent(true)
            refresh()
          }
        }}
      >
        <label htmlFor="press-interview-reply">Reply on the record</label>
        <textarea
          id="press-interview-reply"
          rows={3}
          maxLength={4000}
          aria-describedby="press-interview-terms"
          disabled={action.busy}
          value={text}
          onChange={(event) => {
            drafts.set(key, event.target.value)
            setSent(false)
          }}
        />
        <div
          className={[compose.composerFooter, newspaper.interviewFooter].join(
            ' ',
          )}
        >
          <small id="press-interview-terms">
            The paper may quote your reply. Late replies can inform a follow-up.
          </small>
          <Button
            type="submit"
            size="small"
            disabled={action.busy || !text.trim()}
          >
            <Send aria-hidden="true" size={16} /> Send reply
          </Button>
        </div>
      </form>
      {sent && <p role="status">Reply delivered to {notice.byline}.</p>}
      {action.error ? (
        <PressProblem
          operation="Send interview reply"
          error={action.error}
          message="The newsroom hasn’t confirmed your reply. Try sending it again."
        />
      ) : null}
    </>
  )
}

function NoticeLetter({
  notice,
  archived,
  back,
  backLabel,
  refresh,
}: {
  notice: Notice
  archived: boolean
  back: () => void
  backLabel: string
  refresh: () => void
}) {
  const { model, universeName, body } = useGameScreen()
  const attempted = useRef(false)
  const { send: markRead, error: readError } = useNoticeCommand(
    model,
    'ReadPressNotice',
    notice.id,
  )
  const move = useNoticeCommand(
    model,
    archived ? 'RestorePressNotice' : 'HidePressNotice',
    notice.id,
  )
  const read = useCallback(() => {
    if (document.hidden || notice.read || attempted.current) return
    attempted.current = true
    void markRead()
  }, [markRead, notice.read])
  useEffect(() => {
    read()
    document.addEventListener('visibilitychange', read)
    return () => document.removeEventListener('visibilitychange', read)
  }, [read])
  const moveAndReturn = async () => {
    if (await move.send()) back()
  }
  const interview = notice.type === 'Interview'
  const sender = interview ? notice.byline : 'The newsroom'
  const label = interview
    ? 'Interview'
    : notice.type === 'Clipping'
      ? 'Newspaper clipping'
      : 'Newspaper edition'
  return (
    <section className={styles.reader} aria-label={label}>
      <ReaderHeading
        title={interview ? 'Request for comment' : label}
        back={<ReaderBack onClick={back} label={backLabel} />}
        actions={
          <Button
            type="button"
            variant="ghost"
            size="icon-touch"
            title={archived ? 'Move to inbox' : 'Archive'}
            aria-label={archived ? 'Move to inbox' : 'Archive'}
            onClick={() => void moveAndReturn()}
            disabled={move.busy}
          >
            {archived ? <Inbox size={16} /> : <Archive size={16} />}
          </Button>
        }
      />
      {readError && (
        <MailProblem
          message="The message opened, but its read status couldn’t be saved."
          site="MAIL-PRESS-READ"
          operation="Mark opened newspaper notice as read"
          condition={readError}
          retry={() => {
            attempted.current = false
            void read()
          }}
        />
      )}
      {move.error && (
        <MailProblem
          message="The message couldn’t be moved. Try again."
          site="MAIL-PRESS-MOVE"
          operation={
            archived ? 'Restore newspaper notice' : 'Archive newspaper notice'
          }
          condition={move.error}
          retry={() => void moveAndReturn()}
        />
      )}
      <MailLetter
        own={false}
        author={sender}
        sender={sender}
        recipient="you"
        at={notice.created_at}
        body={interview ? notice.question : notice.headline}
        label={label + ' from ' + sender}
      />
      {interview ? (
        <InterviewReply notice={notice} refresh={refresh} />
      ) : (
        <ButtonLink
          {...routeTarget(universeName, 'newspaper', body?.id)}
          search={
            notice.type === 'Clipping'
              ? {
                  section: 'article',
                  clipping: notice.clipping,
                  edition: notice.edition,
                }
              : { edition: notice.edition }
          }
          variant="secondary"
          size="small"
          className={styles.reply}
        >
          {notice.type === 'Clipping' ? 'Read clipping' : 'Read edition'}
        </ButtonLink>
      )}
    </section>
  )
}

export function InboxNotice({
  id,
  archived,
  back,
  backLabel,
}: {
  id: string
  archived: boolean
  back: () => void
  backLabel: string
}) {
  const { model } = useGameScreen()
  const mounted = useRef(false)
  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])
  const find = useCallback(async () => {
    // A copied or legacy link can refer to mail the recipient has since moved.
    await model.refreshMailbox(archived)
    const folder = archived ? 'archivedMailbox' : 'mailbox'
    if (model.store.getState()[folder]?.pressNotices?.some((n) => n.id === id))
      return folder
    const other = archived ? 'mailbox' : 'archivedMailbox'
    await model.refreshMailbox(!archived)
    return model.store.getState()[other]?.pressNotices?.some((n) => n.id === id)
      ? other
      : null
  }, [model, id, archived])
  const request = useRead(find)
  const inInbox = useStore(model.store, (s) =>
    s.mailbox?.pressNotices?.find((n) => n.id === id),
  )
  const inArchive = useStore(model.store, (s) =>
    s.archivedMailbox?.pressNotices?.find((n) => n.id === id),
  )
  const inArchivedFolder =
    request.value === undefined
      ? archived
        ? !!inArchive
        : !inInbox
      : request.value === 'archivedMailbox'
  const notice =
    request.value === null ? undefined : inArchivedFolder ? inArchive : inInbox
  const afterReply = () => {
    model.invalidateMailbox()
    request.refresh()
  }
  return (
    <LoadingRegion loading={request.loading && !notice} label="Opening message">
      {!notice && <ReaderBack onClick={back} label={backLabel} />}
      {request.error ? (
        <MailProblem
          message="This message couldn’t load. Try again."
          site="MAIL-PRESS-OPEN"
          operation="Read recipient’s newspaper notice"
          condition={mailCondition(request.error)}
          retry={request.refresh}
        />
      ) : null}
      {notice ? (
        <NoticeLetter
          notice={notice}
          archived={inArchivedFolder}
          back={() => {
            if (mounted.current) back()
          }}
          backLabel={backLabel}
          refresh={afterReply}
        />
      ) : request.value === null && !request.error ? (
        <p>This message is unavailable.</p>
      ) : null}
    </LoadingRegion>
  )
}
