import { printedText } from './printed-text'
import { ThumbsDown, ThumbsUp } from 'lucide-react'
import {
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from 'react'
import { Button } from '../../ui/button'
import { Field, Form, Select, Textarea } from '../../ui/form'
import { ArticleActions } from './editorial'
import { focusComposer } from './composer-focus'
import { PressProblem } from './controls'
import { usePress, usePressAction, useRead } from './data'
import type { Action, Clipping } from './model'
import styles from './newspaper.module.css'

type Vote = Extract<Action, { type: 'SetArticleVote' }>['vote']

export function useArticleFeedback(clipping: string) {
  const { api, scope } = usePress()!
  const read = useCallback(
    () => api.query({ type: 'ArticleFeedback', clipping }),
    [api, clipping],
  )
  return useRead(read, true, undefined, scope + ':' + clipping)
}
function ArticleVotes({
  clipping,
  read,
}: {
  clipping: string
  read: ReturnType<typeof useArticleFeedback>
}) {
  const action = usePressAction()
  const lastAttempt = useRef<Vote>(null)
  const selected = read.value?.vote ?? null
  async function save(vote: Vote) {
    lastAttempt.current = vote
    if (await action.send({ type: 'SetArticleVote', clipping, vote }))
      read.refresh()
  }
  return (
    <>
      <div
        className={styles.votePair}
        role="group"
        aria-label="Rate this article"
        aria-busy={action.busy || read.loading}
      >
        {(['Up', 'Down'] as const).map((vote) => {
          const pressed = selected === vote
          const Icon = vote === 'Up' ? ThumbsUp : ThumbsDown
          const label = vote === 'Up' ? 'Thumbs up' : 'Thumbs down'
          return (
            <Button
              key={vote}
              type="button"
              variant="ghost"
              size="icon-touch"
              className={styles.vote}
              aria-pressed={pressed}
              title={pressed ? 'Remove your vote' : label}
              aria-label={label}
              disabled={action.busy || read.loading || !read.value}
              onClick={() => void save(pressed ? null : vote)}
            >
              <Icon
                size={16}
                aria-hidden="true"
                fill={pressed ? 'currentColor' : 'none'}
              />
            </Button>
          )
        })}
      </div>
      {read.error ? (
        <PressProblem
          operation="Read article vote and writer availability"
          error={read.error}
          message="We couldn’t load your vote or check whether you can message the writer. Try again."
          retry={read.refresh}
        />
      ) : null}
      {action.error ? (
        <PressProblem
          operation="Save article vote"
          error={action.error}
          message="Your vote couldn’t be confirmed."
          retry={() => void save(lastAttempt.current)}
        />
      ) : null}
    </>
  )
}

function selectedPassage(article: HTMLElement | null, story: Clipping) {
  const selection = window.getSelection()
  if (
    !article ||
    !selection?.rangeCount ||
    !article.contains(selection.getRangeAt(0).commonAncestorContainer)
  )
    return null
  // Browser selection text inserts line breaks around some emblem layers.
  // Read just the selected prose, preserving its own block boundaries.
  const fragment = selection.getRangeAt(0).cloneContents()
  fragment
    .querySelectorAll('[aria-hidden="true"]')
    .forEach((mark) => mark.remove())
  fragment
    .querySelectorAll('br, hr, p, li, h1, h2, h3, pre, blockquote')
    .forEach((block) => block.after(' '))
  const value = fragment.textContent.replace(/\s+/g, ' ').trim()
  if (!value || Array.from(value).length > 1000) return null
  return printedText(story.headline).includes(value) ||
    printedText(story.dek).includes(value) ||
    printedText(story.body, 'body').includes(value)
    ? value
    : null
}

export function ReaderFeedback({
  ref,
  read: feedback,
  story,
  universe,
  children,
}: {
  read: ReturnType<typeof useArticleFeedback>
  ref: RefObject<HTMLElement | null>
  story: Clipping
  universe: string
  children: ReactNode
}) {
  const [panel, setPanel] = useState<'editor' | 'writer' | null>(null)
  const open = panel === 'editor'
  const personal = panel === 'writer'
  const [note, setNote] = useState('')
  const [noteSent, setNoteSent] = useState(false)
  const noteInput = useRef<HTMLTextAreaElement>(null)
  const writer = useRef<HTMLButtonElement>(null)
  const noteAction = usePressAction()
  const [sent, setSent] = useState(false)
  const [body, setBody] = useState('')
  const [anonymous, setAnonymous] = useState(false)
  const [mayPrint, setMayPrint] = useState(false)
  const [passage, setPassage] = useState<string | null>(null)
  const pendingSelection = useRef<string | null>(null)
  const panelId = useId()
  const letter = useRef<HTMLTextAreaElement>(null)
  const toggle = useRef<HTMLButtonElement>(null)
  const action = usePressAction()
  useEffect(() => {
    if (open) focusComposer(letter.current)
    else if (personal) focusComposer(noteInput.current)
    else if (sent) toggle.current?.focus()
    else if (noteSent) writer.current?.focus()
  }, [open, personal, sent, noteSent])
  return (
    <section
      className={styles.readerFeedback}
      ref={ref}
      id="reader-feedback"
      tabIndex={-1}
      aria-label="Reader feedback"
    >
      <ArticleActions
        universe={universe}
        id={story.id}
        leadingActions={
          <>
            <ArticleVotes clipping={story.id} read={feedback} />
            <Button
              ref={toggle}
              type="button"
              variant="ghost"
              className={styles.articleAction}
              aria-expanded={open}
              aria-controls={open ? panelId : undefined}
              disabled={action.busy || noteAction.busy}
              onPointerDown={(e) => {
                pendingSelection.current = selectedPassage(
                  e.currentTarget.closest('article'),
                  story,
                )
              }}
              onClick={(e) => {
                if (!open) {
                  const selection =
                    (e.detail > 0 && pendingSelection.current) ||
                    selectedPassage(e.currentTarget.closest('article'), story)
                  if (selection) setPassage(selection)
                  setSent(false)
                }
                pendingSelection.current = null
                setNoteSent(false)
                setPanel(open ? null : 'editor')
              }}
            >
              Write to the editor
            </Button>
            {story.author_id &&
              (feedback.value?.can_message_author ||
                personal ||
                !!note.trim()) && (
                <Button
                  ref={writer}
                  type="button"
                  variant="ghost"
                  className={styles.articleAction}
                  aria-expanded={personal}
                  aria-controls={personal ? panelId : undefined}
                  disabled={action.busy || noteAction.busy}
                  onClick={() => {
                    setNoteSent(false)
                    setSent(false)
                    setPanel(personal ? null : 'writer')
                  }}
                >
                  Message {story.byline}
                </Button>
              )}
          </>
        }
      >
        {children}
      </ArticleActions>
      {noteSent && (
        <span className={styles.letterStatus} role="status">
          Personal note sent. Follow the conversation in your inbox.
        </span>
      )}
      {personal && (
        <Form
          id={panelId}
          className={styles.letterForm}
          onSubmit={async (e) => {
            e.preventDefault()
            if (!note.trim() || !feedback.value?.can_message_author) return
            if (
              await noteAction.send({
                type: 'WriteToAuthor',
                clipping: story.id,
                body: note.trim(),
              })
            ) {
              setNote('')
              setPanel(null)
              setNoteSent(true)
            }
          }}
        >
          <Field>
            Personal note to {story.byline}
            <Textarea
              ref={noteInput}
              required
              maxLength={4000}
              rows={3}
              disabled={noteAction.busy}
              value={note}
              onChange={(e) => setNote(e.target.value)}
            />
          </Field>
          <small>
            {story.byline} will see your name and this clipping. Your note stays
            out of print.
          </small>
          {feedback.value?.can_message_author === false && (
            <p role="status">
              This writer has left the paper. You can still write to the editor.
            </p>
          )}
          {noteAction.error ? (
            <PressProblem
              operation="Send personal note"
              error={noteAction.error}
              message={
                feedback.value?.can_message_author
                  ? 'Delivery wasn’t confirmed. Your note is here to retry.'
                  : 'Delivery wasn’t confirmed. You can copy your draft.'
              }
            />
          ) : null}
          <Button
            type="submit"
            size="small"
            disabled={
              !note.trim() ||
              noteAction.busy ||
              !feedback.value?.can_message_author
            }
          >
            Send personal note
          </Button>
        </Form>
      )}
      {sent && (
        <span className={styles.letterStatus} role="status">
          Letter sent.
        </span>
      )}
      {open && (
        <Form
          id={panelId}
          className={styles.letterForm}
          onSubmit={async (e) => {
            e.preventDefault()
            if (!body.trim()) return
            if (
              await action.send({
                type: 'WriteToEditor',
                clipping: story.id,
                body: body.trim(),
                anonymous,
                may_print: mayPrint,
                passage,
              })
            ) {
              setPanel(null)
              setBody('')
              setPassage(null)
              setAnonymous(false)
              setMayPrint(false)
              setSent(true)
            }
          }}
        >
          {passage && (
            <div className={styles.letterPassage}>
              <blockquote>{passage}</blockquote>
              <Button
                variant="ghost"
                type="button"
                className={styles.articleAction}
                onClick={() => setPassage(null)}
              >
                Remove passage
              </Button>
            </div>
          )}
          <Field>
            Your letter
            <Textarea
              ref={letter}
              value={body}
              maxLength={4000}
              rows={3}
              required
              disabled={action.busy}
              onChange={(e) => setBody(e.target.value)}
            />
          </Field>
          <Field>
            Attribution
            <Select
              value={anonymous ? 'anonymous' : 'signed'}
              onChange={(e) => setAnonymous(e.target.value === 'anonymous')}
              disabled={action.busy}
            >
              <option value="signed">Me</option>
              <option value="anonymous">Anonymous</option>
            </Select>
          </Field>
          <label className={styles.printPermission}>
            <input
              type="checkbox"
              checked={mayPrint}
              onChange={(e) => setMayPrint(e.target.checked)}
              disabled={action.busy}
            />
            The paper may print this letter
          </label>
          {action.error ? (
            <PressProblem
              operation="Send reader letter"
              error={action.error}
              message="Delivery couldn’t be confirmed. Your letter is here to retry."
            />
          ) : null}
          <Button
            type="submit"
            size="small"
            disabled={!body.trim() || action.busy}
          >
            {action.busy ? 'Sending…' : 'Send letter'}
          </Button>
        </Form>
      )}
    </section>
  )
}
