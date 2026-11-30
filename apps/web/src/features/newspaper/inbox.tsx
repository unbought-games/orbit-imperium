import { useCallback, useState } from 'react'
import { Button } from '../../ui/button'
import { Form, Field, Textarea } from '../../ui/form'
import { Timestamp } from '../../ui/timestamp'
import { LoadingRegion } from '../../ui/loading-region'
import { PressLink, PressProblem } from './controls'
import { usePress, usePressAction, useRead } from './data'
import type { Notice } from './model'
import styles from './newspaper.module.css'

function PressLetter({
  notice,
  refresh,
}: {
  notice: Notice
  refresh: () => void
}) {
  const [text, setText] = useState('')
  const [sent, setSent] = useState(false)
  const action = usePressAction()
  return (
    <article className={styles.letter}>
      <div className={styles.letterMeta}>
        <span>
          {notice.type === 'Interview' ? notice.byline : 'The newsroom'}
        </span>
        <Timestamp value={notice.created_at} defaultView="local" />
      </div>
      {notice.type === 'Interview' ? (
        <>
          <h3>Request for comment</h3>
          <p className={styles.question}>{notice.question}</p>
          <p>
            Filing deadline ·{' '}
            <Timestamp value={notice.deadline} defaultView="local" />
          </p>
          {notice.replies.map((reply) => (
            <blockquote key={reply.id}>
              <small>
                Your reply ·{' '}
                <Timestamp value={reply.sent_at} defaultView="local" />
              </small>
              <p>{reply.body}</p>
            </blockquote>
          ))}
          <Form
            onSubmit={async (e) => {
              e.preventDefault()
              if (
                text.trim() &&
                (await action.send({
                  type: 'Reply',
                  interview: notice.interview,
                  body: text,
                }))
              ) {
                setText('')
                setSent(true)
                refresh()
              }
            }}
          >
            <Field>
              Reply on the record
              <Textarea
                rows={3}
                maxLength={4000}
                value={text}
                onChange={(e) => {
                  setSent(false)
                  setText(e.target.value)
                }}
              />
            </Field>
            <small>
              The paper may quote your reply. Late replies can inform a
              follow-up.
            </small>
            <Button size="small" disabled={!text.trim() || action.busy}>
              Send reply
            </Button>
          </Form>
          {sent && <p role="status">Reply delivered to {notice.byline}.</p>}
        </>
      ) : (
        <h3>
          <PressLink
            search={
              notice.type === 'Clipping'
                ? {
                    section: 'article',
                    clipping: notice.clipping,
                    edition: notice.edition,
                  }
                : { edition: notice.edition }
            }
          >
            {notice.headline}
          </PressLink>
        </h3>
      )}
      {!notice.read && (
        <Button
          variant="ghost"
          size="small"
          disabled={action.busy}
          onClick={async () => {
            if (await action.send({ type: 'ReadNotice', notice: notice.id }))
              refresh()
          }}
        >
          Mark as read
        </Button>
      )}
      {action.error ? (
        <PressProblem
          operation="Update press letter"
          error={action.error}
          message="The newsroom hasn’t confirmed this action. Try again."
        />
      ) : null}
    </article>
  )
}
export function PressInbox({ before }: { before?: number }) {
  const { api } = usePress()!
  const page = useRead(
    useCallback(
      () => api.query({ type: 'Inbox', before: before ?? null }),
      [api, before],
    ),
    true,
  )
  return (
    <section className={styles.inner}>
      <h2>Press mail</h2>
      <LoadingRegion
        loading={page.loading && !page.value}
        label="Opening press mail"
      >
        {page.error ? (
          <PressProblem
            operation="Open press mail"
            error={page.error}
            message="Your press mail couldn’t load."
            retry={page.refresh}
          />
        ) : null}
        {page.value && (
          <>
            {!page.value.notices.length && (
              <p>
                No letters from the newsroom yet. Interview requests and
                published clippings arrive here.
              </p>
            )}
            {page.value.notices.map((notice) => (
              <PressLetter
                key={notice.id}
                notice={notice}
                refresh={page.refresh}
              />
            ))}
            <div className={styles.pager}>
              {before && (
                <PressLink search={{ section: 'inbox' }}>
                  Newest letters
                </PressLink>
              )}
              {page.value.next_before && (
                <PressLink
                  search={{ section: 'inbox', before: page.value.next_before }}
                >
                  Older letters →
                </PressLink>
              )}
            </div>
          </>
        )}
      </LoadingRegion>
    </section>
  )
}
