import type { MouseEvent, ReactNode } from 'react'
import { ArrowLeft } from 'lucide-react'
import { Button, ButtonLink } from '../../ui/button'
import { routeTarget } from '../../shell/route-target'
import type { MessagesSearch } from '../../shell/page-search'
import { Markdown } from '../alliances/shared'
import { messageDay, messageTime } from './presentation'
import styles from './mail-reader.module.css'

export function ReaderBack({
  label,
  onClick,
  target,
}: {
  label: string
  onClick?: (event: MouseEvent<HTMLElement>) => void
  target?: ReturnType<typeof routeTarget> & { search?: MessagesSearch }
}) {
  const props = {
    variant: 'ghost',
    size: 'icon-large',
    'aria-label': label,
    title: label,
    onClick,
  } as const
  const arrow = <ArrowLeft size={16} aria-hidden="true" />
  return target ? (
    <ButtonLink {...target} {...props} activeOptions={{ exact: true }}>
      {arrow}
    </ButtonLink>
  ) : (
    <Button type="button" {...props}>
      {arrow}
    </Button>
  )
}

export function ReaderHeading({
  back,
  title,
  metadata,
  actions,
}: {
  back: ReactNode
  title: ReactNode
  metadata?: ReactNode
  actions?: ReactNode
}) {
  return (
    <header className={styles.heading}>
      {back}
      <h2>{title}</h2>
      {metadata && <div className={styles.headingTime}>{metadata}</div>}
      {actions}
    </header>
  )
}

export function MailTime({ at }: { at: number }) {
  return (
    <time dateTime={new Date(at).toISOString()}>
      {messageDay(at)} · {messageTime(at)}
    </time>
  )
}

export function MailLetter({
  author,
  sender,
  portrait,
  own,
  recipient,
  at,
  body,
  label,
}: {
  author: ReactNode
  sender: string
  portrait?: ReactNode
  own: boolean
  recipient: string
  at: number
  body: string
  label: string
}) {
  return (
    <article className={styles.circularLetter} aria-label={label}>
      <span className={styles.senderMark} data-own={own} aria-hidden="true">
        {portrait ?? Array.from(sender.trim())[0]?.toLocaleUpperCase()}
      </span>
      <div className={styles.envelope}>
        <div className={styles.author}>{author}</div>
        <MailTime at={at} />
        <div className={styles.recipient}>To {recipient}</div>
      </div>
      <div className={styles.threadBody}>
        <Markdown text={body} />
      </div>
    </article>
  )
}
