import {
  Component,
  createRef,
  Fragment,
  useId,
  useMemo,
  useState,
  type ReactNode,
} from 'react'
import { ChevronDown, ChevronsUpDown, ChevronUp } from 'lucide-react'
import type { SocialContact, SocialView } from '../../client-model/social'
import { Button } from '../../ui/button'
import { Markdown } from '../alliances/shared'
import { markdownPreview } from '../alliances/markdown'
import { PlayerName } from '../player-name'
import { MailTime } from './mail-letter'
import styles from './mail-reader.module.css'

type Message = SocialView['messages'][number]

function focusRevealedMessage(button: HTMLButtonElement | null) {
  button?.focus({ preventScroll: true })
}

function ConversationLetter({
  message,
  contact,
  own,
  latest,
  firstRevealed,
}: {
  message: Message
  contact: SocialContact
  own: boolean
  latest: boolean
  firstRevealed: boolean
}) {
  const [choice, setChoice] = useState<boolean | null>(null)
  const open = choice ?? latest
  const bodyId = useId()
  const sender = own ? 'You' : contact.username
  const recipient = own ? contact.username : 'you'
  const preview = useMemo(() => markdownPreview(message.body), [message.body])
  return (
    <article
      className={styles.threadLetter}
      aria-label={`Message from ${own ? 'you' : sender} to ${recipient}`}
    >
      <button
        ref={firstRevealed ? focusRevealedMessage : undefined}
        className={styles.letterToggle}
        type="button"
        aria-expanded={open}
        aria-controls={bodyId}
        onClick={() => setChoice(!open)}
      >
        <span className={styles.senderMark} data-own={own} aria-hidden="true">
          {Array.from(sender.trim())[0]?.toLocaleUpperCase()}
        </span>
        <span className={styles.author}>
          {own ? (
            'You'
          ) : (
            <PlayerName
              player={contact.player}
              fallback={contact.username}
              showBotLabel={false}
              interactive={false}
              linkAlliance={false}
            />
          )}
        </span>
        <MailTime at={message.sent_at} />
        {open ? (
          <ChevronUp size={14} aria-hidden="true" />
        ) : (
          <ChevronDown size={14} aria-hidden="true" />
        )}
        <span className={open ? styles.toLine : styles.snippet}>
          {open ? `To ${recipient}` : preview}
        </span>
      </button>
      <div id={bodyId} hidden={!open} className={styles.threadBody}>
        {open && <Markdown text={message.body} />}
      </div>
    </article>
  )
}

// Measure across the DOM commit itself. A queued load can finish after the
// reader has scrolled or moved focus since pressing Load older messages.
class HistoryPage extends Component<{ first: string; children: ReactNode }> {
  private list = createRef<HTMLDivElement>()

  getSnapshotBeforeUpdate(previous: Readonly<typeof this.props>) {
    if (previous.first === this.props.first) return null
    const anchor = this.list.current?.firstElementChild
    if (!anchor) return null
    const top = anchor.getBoundingClientRect().top
    return top < window.innerHeight ? { anchor, top } : null
  }

  componentDidUpdate(
    _previous: Readonly<typeof this.props>,
    _state: unknown,
    snapshot: { anchor: Element; top: number } | null,
  ) {
    if (snapshot?.anchor.isConnected) {
      window.scrollBy({
        top: snapshot.anchor.getBoundingClientRect().top - snapshot.top,
        behavior: 'instant',
      })
    }
  }

  render() {
    return <div ref={this.list}>{this.props.children}</div>
  }
}

export function ConversationHistory({
  messages,
  contact,
  self,
}: {
  messages: Message[]
  contact: SocialContact
  self: string
}) {
  // Keep the fold anchored to the messages it originally represented. New
  // arrivals and fetched pages must not pull a row out from under the reader.
  const [middle] = useState(
    () =>
      new Set(
        messages.length >= 5 ? messages.slice(1, -2).map((m) => m.id) : [],
      ),
  )
  const [revealed, setRevealed] = useState(false)
  const firstMiddle = middle.values().next().value
  return (
    <HistoryPage first={messages[0].id}>
      {messages.map((message, index) => (
        <Fragment key={message.id}>
          {!revealed && message.id === firstMiddle && (
            <div className={styles.fold}>
              <Button
                type="button"
                variant="ghost"
                size="icon-large"
                padding="none"
                className={styles.count}
                aria-label={`Show ${middle.size} earlier messages`}
                aria-expanded={false}
                onClick={() => setRevealed(true)}
              >
                <span className={styles.countValue}>{middle.size}</span>
                <ChevronsUpDown aria-hidden="true" size={18} />
              </Button>
            </div>
          )}
          {(revealed || !middle.has(message.id)) && (
            <ConversationLetter
              message={message}
              contact={contact}
              own={message.sender === self}
              firstRevealed={message.id === firstMiddle}
              latest={index === messages.length - 1}
            />
          )}
        </Fragment>
      ))}
    </HistoryPage>
  )
}
