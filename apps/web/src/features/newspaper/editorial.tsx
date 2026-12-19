import { InlineCopy, ArticleCopy } from './markdown'
import { useRef, useState, type ReactNode } from 'react'
import { Byline } from './byline'
import { PrintPosition } from './print-position'
import { StorySection } from './story-section'
import { PublishedCorrections } from './published-corrections'
import { Button } from '../../ui/button'
import { Input } from '../../ui/form'
import { copyReportLink } from '../copy-report-link'
import {
  pressArt,
  printedCaption,
  pressDate,
  isRehearsalEdition,
  clippingPath,
  type PrintedClipping,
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
          <span>Tue, Thu &amp; Sat · 12:00 UTC</span>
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
      {caption && (
        <figcaption>
          <InlineCopy>{caption}</InlineCopy>
        </figcaption>
      )}
    </figure>
  ) : null
}
export function ClippingBody({
  story,
  universe,
  edition,
  publicReader = false,
  initialCorrections,
  children,
}: {
  story: Clipping
  universe: string
  edition?: EditionSummary
  initialCorrections?: PrintedClipping['corrections']
  publicReader?: boolean
  children?: ReactNode
}) {
  return (
    <PrintPosition record={story}>
      <article className={styles.article}>
        <StorySection
          story={story}
          edition={edition}
          universe={universe}
          publicReader={publicReader}
          inArticle
        />
        {publicReader ? (
          <h1>
            <InlineCopy>{story.headline}</InlineCopy>
          </h1>
        ) : (
          <h2>
            <InlineCopy>{story.headline}</InlineCopy>
          </h2>
        )}
        {story.dek && (
          <p className={styles.dek}>
            <InlineCopy>{story.dek}</InlineCopy>
          </p>
        )}
        <Byline story={story} universe={universe} publicReader={publicReader} />
        <PublishedCorrections
          universe={universe}
          clipping={story.id}
          initial={initialCorrections}
          publicReader={publicReader}
        />
        {story.image && <Photograph image={story.image} />}
        <ArticleCopy body={story.body} mentions={story.mentions} />
        {children}
      </article>
    </PrintPosition>
  )
}
export function ArticleActions({
  universe,
  id,
  leadingActions,
  children,
}: {
  universe: string
  id: string
  leadingActions?: ReactNode
  children?: ReactNode
}) {
  const [open, setOpen] = useState(false)
  const [copied, setCopied] = useState('')
  const input = useRef<HTMLInputElement>(null)
  const url = new URL(clippingPath(universe, id), window.location.origin).href
  return (
    <div className={styles.articleActions}>
      {leadingActions}
      <Button
        variant="ghost"
        className={styles.articleAction}
        aria-expanded={open}
        onClick={() => {
          setOpen(!open)
          setCopied('')
        }}
      >
        Share clipping
      </Button>
      {children}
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
