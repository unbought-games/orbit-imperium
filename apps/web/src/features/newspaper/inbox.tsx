import { printedText } from './printed-text'
import { useCallback, useEffect, useRef } from 'react'
import { useStore } from 'zustand'
import { Archive, Inbox } from 'lucide-react'
import { Button, ButtonLink } from '../../ui/button'
import { LoadingRegion } from '../../ui/loading-region'
import { conversationTitle } from './correspondence'
import { Conversation, ConversationHeading } from './conversation'
import { useGameScreen } from '../../shell/screen-context'
import { routeTarget } from '../../shell/route-target'
import { MailLetter, ReaderBack, ReaderHeading } from '../social/mail-letter'
import { MailProblem, mailCondition } from '../social/mail-problem'
import { useNoticeCommand } from '../social/use-notice-command'
import { useRead } from './data'
import type { Notice } from './model'
import styles from '../social/mail-reader.module.css'

function NoticeLetter({
  notice,
  archived,
  back,
  backLabel,
  refresh,
  refreshing,
}: {
  notice: Notice
  archived: boolean
  back: () => void
  backLabel: string
  refresh: () => void
  refreshing: boolean
}) {
  const { model, universeName, body } = useGameScreen()
  const attempted = useRef<number | null>(null)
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
    if (document.hidden || notice.read || attempted.current === notice.sequence)
      return
    attempted.current = notice.sequence
    void markRead()
  }, [markRead, notice.read, notice.sequence])
  useEffect(() => {
    read()
    document.addEventListener('visibilitychange', read)
    return () => document.removeEventListener('visibilitychange', read)
  }, [read])
  const moveAndReturn = async () => {
    if (await move.send()) back()
  }
  const interview = notice.type === 'Interview'
  const label = interview
    ? conversationTitle(notice)
    : notice.type === 'Clipping'
      ? 'Newspaper clipping'
      : 'Newspaper edition'
  return (
    <section className={styles.reader} aria-label={label}>
      <ReaderHeading
        title={
          interview ? (
            <ConversationHeading notice={notice} label={label} />
          ) : (
            label
          )
        }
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
            attempted.current = null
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
      {interview ? (
        <Conversation
          notice={notice}
          refresh={refresh}
          refreshing={refreshing}
        />
      ) : (
        <>
          <MailLetter
            own={false}
            author="The newsroom"
            sender="The newsroom"
            recipient="you"
            at={notice.created_at}
            body={printedText(notice.headline)}
            label={label + ' from The newsroom'}
          />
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
        </>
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
          refreshing={request.loading}
        />
      ) : request.value === null && !request.error ? (
        <p>This message is unavailable.</p>
      ) : null}
    </LoadingRegion>
  )
}
