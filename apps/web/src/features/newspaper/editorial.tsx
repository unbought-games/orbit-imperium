import { useRef, useState, type ReactNode } from 'react'
import { PublishedCorrections } from './published-corrections'
import { Share2 } from 'lucide-react'
import { Button } from '../../ui/button'
import { Input } from '../../ui/form'
import { copyReportLink } from '../copy-report-link'
import {
  pressArt,
  pressDate,
  clippingPath,
  type EditionSummary,
  type Clipping,
  type PressImage,
} from './model'
import styles from './newspaper.module.css'

export function Masthead({
  issue,
  name,
  children,
}: {
  issue?: EditionSummary
  name: string
  children?: ReactNode
}) {
  return (
    <header className={styles.masthead}>
      <div className={styles.dateline}>
        <span>{issue ? pressDate(issue.published_at) : 'Daily newspaper'}</span>
        <span>
          {issue ? 'Edition No. ' + issue.number : 'Published at 12:00 UTC'}
        </span>
      </div>
      <h2>{issue?.masthead ?? name}</h2>
      {children}
    </header>
  )
}
export function Photograph({ image }: { image: PressImage }) {
  const src = pressArt(image.src)
  return src ? (
    <figure className={styles.photograph}>
      <div>
        <img src={src} alt={image.alt} />
      </div>
      {image.caption && <figcaption>{image.caption}</figcaption>}
    </figure>
  ) : null
}
export function ClippingBody({
  story,
  universe,
  publicReader = false,
  children,
}: {
  story: Clipping
  universe: string
  publicReader?: boolean
  children?: ReactNode
}) {
  return (
    <article className={styles.article}>
      <div className={styles.kicker}>{story.section}</div>
      <h2>{story.headline}</h2>
      {story.dek && <p className={styles.dek}>{story.dek}</p>}
      <p className={styles.byline}>By {story.byline}</p>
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
