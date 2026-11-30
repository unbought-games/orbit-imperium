import { useRef, useState, type ReactNode } from 'react'
import { Byline } from './byline'
import { PrintPosition } from './print-position'
import { PressLink } from './controls'
import { PublishedCorrections } from './published-corrections'
import { ArrowLeft, Share2 } from 'lucide-react'
import { Button } from '../../ui/button'
import { Input } from '../../ui/form'
import { copyReportLink } from '../copy-report-link'
import {
  pressArt,
  printedCaption,
  pressDate,
  isRehearsalEdition,
  clippingPath,
  editionPath,
  type EditionSummary,
  type Clipping,
  type PressImage,
} from './model'
import styles from './newspaper.module.css'

export function Masthead({
  issue,
  name,
  archived = false,
}: {
  issue?: EditionSummary
  name: string
  archived?: boolean
}) {
  const advanced = issue && isRehearsalEdition(issue)
  return (
    <header className={styles.masthead}>
      <h2>{issue?.masthead?.trim() || name}</h2>
      <div className={styles.dateline}>
        {issue ? (
          <>
            <time dateTime={new Date(issue.published_at).toISOString()}>
              {pressDate(issue.published_at)} UTC
            </time>
            <span>
              {archived ? 'Archived edition' : 'Edition'} No. {issue.number}
            </span>
          </>
        ) : (
          <span>Daily newspaper · 12:00 UTC</span>
        )}
      </div>
      {advanced && (
        <p className={styles.rehearsal}>
          Development edition · Press clock advanced
        </p>
      )}
    </header>
  )
}
export function PublicationCredit({
  name,
  issue,
}: {
  name: string
  issue?: EditionSummary
}) {
  return (
    <header className={styles.publicationCredit}>
      <h2>{name}</h2>
      {issue && (
        <small>
          Edition No. {issue.number} ·{' '}
          <time dateTime={new Date(issue.published_at).toISOString()}>
            {pressDate(issue.published_at)} UTC
          </time>
          {isRehearsalEdition(issue) && ' · Time-advanced development edition'}
        </small>
      )}
    </header>
  )
}
export function Photograph({ image }: { image: PressImage }) {
  const src = pressArt(image.src)
  const caption = printedCaption(image.caption)
  return src ? (
    <figure
      className={styles.photograph}
      data-landscape={src.startsWith('/v1/public/universes/') || undefined}
    >
      <div>
        <img src={src} alt={image.alt} />
      </div>
      {caption && <figcaption>{caption}</figcaption>}
    </figure>
  ) : null
}
export function ClippingBody({
  story,
  universe,
  issueNumber,
  publicReader = false,
  children,
}: {
  story: Clipping
  universe: string
  issueNumber?: number
  publicReader?: boolean
  children?: ReactNode
}) {
  const returnLabel = (
    <>
      <ArrowLeft aria-hidden="true" size={16} />
      Back to edition{issueNumber ? ' No. ' + issueNumber : ''}
    </>
  )
  return (
    <PrintPosition record={story}>
      <article className={styles.article}>
        {publicReader ? (
          <a
            className={styles.editionBack}
            href={editionPath(universe, story.edition)}
          >
            {returnLabel}
          </a>
        ) : (
          <PressLink
            className={styles.editionBack}
            search={{ edition: story.edition }}
          >
            {returnLabel}
          </PressLink>
        )}
        <div className={styles.kicker}>{story.section}</div>
        <h2>{story.headline}</h2>
        {story.dek && <p className={styles.dek}>{story.dek}</p>}
        <Byline story={story} universe={universe} publicReader={publicReader} />
        <PublishedCorrections
          universe={universe}
          clipping={story.id}
          publicReader={publicReader}
        />
        {story.image && <Photograph image={story.image} />}
        <div className={styles.copy}>
          {story.body
            .split(/\n+/)
            .filter(Boolean)
            .map((p, i) => (
              <p key={i}>{p}</p>
            ))}
        </div>
        {children}
      </article>
    </PrintPosition>
  )
}
export function ShareClipping({
  universe,
  id,
}: {
  universe: string
  id: string
}) {
  const [open, setOpen] = useState(false)
  const [copied, setCopied] = useState('')
  const input = useRef<HTMLInputElement>(null)
  const url = new URL(clippingPath(universe, id), window.location.origin).href
  return (
    <div className={styles.share}>
      <Button
        variant="secondary"
        size="small"
        aria-expanded={open}
        onClick={() => {
          setOpen(!open)
          setCopied('')
        }}
      >
        <Share2 size={16} />
        Share clipping
      </Button>
      {open && (
        <div className={styles.copyLink}>
          <Input
            aria-label="Public clipping link"
            value={url}
            readOnly
            ref={input}
            onFocus={(e) => e.currentTarget.select()}
          />
          <Button
            size="small"
            onClick={async () =>
              setCopied(
                input.current && (await copyReportLink(input.current))
                  ? 'Copied'
                  : 'Select and copy the link.',
              )
            }
          >
            Copy link
          </Button>
          <span role="status">{copied}</span>
        </div>
      )}
    </div>
  )
}
