import { ThumbsDown, ThumbsUp } from 'lucide-react'
import {
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
  type ReactNode,
} from 'react'
import { Button } from '../../ui/button'
import { Field, Form, Select, Textarea } from '../../ui/form'
import { ArticleActions } from './editorial'
import { PressProblem } from './controls'
import { usePress, usePressAction, useRead } from './data'
import type { Action, Clipping } from './model'
import styles from './newspaper.module.css'

type Vote = Extract<Action, { type: 'SetArticleVote' }>['vote']

function ArticleVotes({ clipping }: { clipping: string }) {
  const { api } = usePress()!
  const action = usePressAction()
  const read = useRead(
    useCallback(
      () => api.query({ type: 'ArticleFeedback', clipping }),
      [api, clipping],
    ),
    true,
  )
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
          operation="Read article vote"
          error={read.error}
          message="Your vote couldn’t load."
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
  const value = selection.toString().trim()
  if (!value || Array.from(value).length > 1000) return null
  return [story.headline, story.dek, story.body].some((field) =>
    field?.includes(value),
  )
    ? value
    : null
}

export function ReaderFeedback({
  story,
  universe,
  children,
}: {
  story: Clipping
  universe: string
  children: ReactNode
}) {
  const [open, setOpen] = useState(false)
  const [sent, setSent] = useState(false)
  const [body, setBody] = useState('')
  const [anonymous, setAnonymous] = useState(false)
  const [mayPrint, setMayPrint] = useState(false)
  const [passage, setPassage] = useState<string | null>(null)
  const pendingSelection = useRef<string | null>(null)
  const panelId = useId()
  const letter = useRef<HTMLTextAreaElement>(null)
  const toggle = useRef<HTMLButtonElement>(null)
  const container = useRef<HTMLElement>(null)
  const action = usePressAction()
  useEffect(() => {
    if (open) letter.current?.focus()
    else if (sent) toggle.current?.focus()
  }, [open, sent])
  useEffect(() => {
    if (window.location.hash !== '#reader-feedback') return
    // On sign-in the shell can focus its controls before the clipping arrives.
    // The explicit fragment owns the destination once its lazy content mounts.
    const frame = requestAnimationFrame(() => {
      const section = container.current
      if (section && window.location.hash === '#reader-feedback') {
        section.focus({ preventScroll: true })
        section.scrollIntoView({ block: 'center' })
      }
    })
    return () => cancelAnimationFrame(frame)
  }, [story.id])
  return (
    <section
      className={styles.readerFeedback}
      ref={container}
      id="reader-feedback"
      tabIndex={-1}
      aria-label="Reader feedback"
    >
      <ArticleActions
        universe={universe}
        id={story.id}
        leadingActions={
          <>
            <ArticleVotes clipping={story.id} />
            <Button
              ref={toggle}
              type="button"
              variant="ghost"
              className={styles.articleAction}
              aria-expanded={open}
              aria-controls={open ? panelId : undefined}
              disabled={action.busy}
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
                setOpen(!open)
              }}
            >
              Write to the editor
            </Button>
          </>
        }
      >
        {children}
      </ArticleActions>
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
              setOpen(false)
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
