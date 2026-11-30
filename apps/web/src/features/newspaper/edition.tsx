import { useCallback } from 'react'
import { ArrowUpRight } from 'lucide-react'
import {
  readEdition,
  listEditions,
  readClipping,
} from '../../adapters/newspaper'
import { LoadingRegion } from '../../ui/loading-region'
import { useGameScreen } from '../../shell/screen-context'
import { routeTarget } from '../../shell/route-target'
import { Link } from '../../ui/link'
import { useMailSession } from '../social/social-session'
import { PressLink, PressProblem } from './controls'
import { ClippingBody, Photograph, ShareClipping, Masthead } from './editorial'
import { useRead, usePress } from './data'
import {
  pressArt,
  pressDate,
  type Clipping,
  type Ad,
  type Edition,
  type PressSearch,
} from './model'
import styles from './newspaper.module.css'

function StoryTeaser({
  story,
  lead = false,
}: {
  story: Clipping
  lead?: boolean
}) {
  const search: PressSearch = {
    section: 'article',
    clipping: story.id,
    edition: story.edition,
  }
  return (
    <article className={lead ? styles.lead : styles.teaser}>
      <div className={styles.kicker}>{story.section}</div>
      <h3>
        <PressLink search={search}>{story.headline}</PressLink>
      </h3>
      {story.dek && <p className={styles.dek}>{story.dek}</p>}
      <p className={styles.byline}>By {story.byline}</p>
      {lead && story.image && <Photograph image={story.image} />}
    </article>
  )
}
function PrintedAd({ ad }: { ad: Ad }) {
  const { view, universeName, body } = useGameScreen()
  const { drafts } = useMailSession()
  const src = pressArt(ad.artwork)
  const mine = view.binding.player === ad.author
  const copy = (
    <>
      <span className={styles.kicker}>
        {ad.kind === 'Display' ? 'Advertisement' : 'Classified'}
      </span>
      {src && <img src={src} alt="" />}
      <strong>{ad.headline}</strong>
      <span>{ad.body}</span>
      <small>
        {mine ? 'Placed by you' : 'Message ' + ad.author_name}{' '}
        {!mine && <ArrowUpRight size={14} />}
      </small>
    </>
  )
  const contact = mine ? (
    <div className={styles.ad}>{copy}</div>
  ) : (
    <Link
      className={styles.ad}
      {...routeTarget(universeName, 'messages', body?.id)}
      search={{ player: ad.author, compose: true }}
      onClick={(e) => {
        if (
          e.button === 0 &&
          !e.metaKey &&
          !e.ctrlKey &&
          !e.shiftKey &&
          !e.altKey &&
          !drafts.get(ad.author)
        )
          drafts.set(ad.author, 'Re: ' + ad.headline + '\n\n')
      }}
    >
      {copy}
    </Link>
  )
  return (
    <div className={styles.adPlacement}>
      {contact}
      {ad.clipping && (
        <PressLink
          className={styles.responseLink}
          search={{ section: 'article', clipping: ad.clipping }}
        >
          Read the clipping this ad answers{' '}
          <ArrowUpRight size={14} aria-hidden="true" />
        </PressLink>
      )}
    </div>
  )
}
function FrontPage({ edition }: { edition: Edition }) {
  const [lead, ...others] = edition.articles
  return (
    <>
      <div className={styles.columns}>
        <div>
          {lead && <StoryTeaser story={lead} lead />}
          {edition.figures.length > 0 && (
            <section
              className={styles.figures}
              aria-label="Universe in figures"
            >
              {edition.figures.map((f, i) => (
                <div key={i}>
                  <strong>{f.value}</strong>
                  <span>{f.label}</span>
                </div>
              ))}
            </section>
          )}
        </div>
        <div className={styles.side}>
          {others.slice(0, 2).map((story) => (
            <StoryTeaser key={story.id} story={story} />
          ))}
          {edition.ads.slice(0, 1).map((ad) => (
            <PrintedAd key={ad.id} ad={ad} />
          ))}
        </div>
      </div>
      {(others.length > 2 || edition.ads.length > 1) && (
        <section
          className={styles.moreStories}
          aria-label="More in this edition"
        >
          {others.slice(2).map((story) => (
            <StoryTeaser key={story.id} story={story} />
          ))}
          {edition.ads.slice(1).map((ad) => (
            <PrintedAd key={ad.id} ad={ad} />
          ))}
        </section>
      )}
    </>
  )
}
export function Reader({ edition }: { edition?: string }) {
  const { view, universeName } = useGameScreen()
  const { latest } = usePress()!
  const current = latest.value?.editions[0]
  const id = edition ?? current?.id
  const universe = view.binding.universe
  const load = useCallback(() => readEdition(universe, id!), [universe, id])
  const result = useRead(id ? load : null)
  const summary = result.value ?? (current?.id === id ? current : undefined)
  const failure = result.error || (!edition && latest.error)
  return (
    <>
      <Masthead name={'The ' + universeName + ' Record'} issue={summary} />
      <LoadingRegion
        label="Loading the edition"
        loading={!summary && (result.loading || (!edition && latest.loading))}
      >
        {failure ? (
          <PressProblem
            operation="Read edition"
            message="The edition couldn’t load. Try again."
            error={failure}
            retry={id ? result.refresh : latest.refresh}
          />
        ) : null}
        {result.value ? (
          <FrontPage edition={result.value} />
        ) : !id && latest.value && !failure ? (
          <div className={styles.empty}>
            <h3>The first edition is in the works</h3>
            <p>
              The paper goes to press at 12:00 UTC. Have a lead for the first
              issue?
            </p>
            <PressLink search={{ section: 'tip' }}>Send a tip</PressLink>
          </div>
        ) : null}
      </LoadingRegion>
    </>
  )
}
export function ArticleReader({ id }: { id: string }) {
  const { view, universeName } = useGameScreen()
  const u = view.binding.universe
  const story = useRead(useCallback(() => readClipping(u, id), [u, id]))
  const eid = story.value?.edition
  const load = useCallback(() => readEdition(u, eid!), [u, eid])
  const issue = useRead(eid ? load : null)
  const clip = story.value
  return (
    <>
      <Masthead name={'The ' + universeName + ' Record'} issue={issue.value} />
      <LoadingRegion loading={story.loading && !clip} label="Opening clipping">
        {story.error ? (
          <PressProblem
            operation="Read clipping"
            message="This clipping couldn’t be opened. Try again."
            error={story.error}
            retry={story.refresh}
          />
        ) : null}
        {clip && (
          <ClippingBody story={clip} universe={u}>
            {clip.corrects && (
              <PressLink
                search={{ section: 'article', clipping: clip.corrects }}
              >
                Read the original clipping
              </PressLink>
            )}
            <div className={styles.articleActions}>
              <ShareClipping universe={u} id={id} />
              <PressLink search={{ section: 'tip', clipping: id }}>
                They got this wrong
              </PressLink>
              <PressLink search={{ section: 'advertise', clipping: id }}>
                Place a response ad
              </PressLink>
            </div>
            <PressLink search={{ edition: clip.edition }}>
              Back to this edition
            </PressLink>
          </ClippingBody>
        )}
      </LoadingRegion>
    </>
  )
}
export function Archive({ before }: { before?: number }) {
  const { view } = useGameScreen()
  const universe = view.binding.universe
  const page = useRead(
    useCallback(() => listEditions(universe, before), [universe, before]),
  )
  return (
    <section className={styles.inner}>
      <h2>Edition archive</h2>
      <LoadingRegion
        loading={page.loading && !page.value}
        label="Loading the archive"
      >
        {page.error ? (
          <PressProblem
            operation="Read archive"
            message="The archive couldn’t load. Try again."
            error={page.error}
            retry={page.refresh}
          />
        ) : null}
        {page.value && (
          <>
            {!page.value.editions.length && <p>No editions on file yet.</p>}
            {page.value.editions.map((issue) => (
              <PressLink
                className={styles.archiveRow}
                key={issue.id}
                search={{ edition: issue.id }}
              >
                <small>
                  No. {issue.number} · {pressDate(issue.published_at)}
                </small>
                <strong>{issue.headline}</strong>
                <ArrowUpRight size={16} />
              </PressLink>
            ))}
            <div className={styles.pager}>
              {before && (
                <PressLink search={{ section: 'archive' }}>
                  Newest editions
                </PressLink>
              )}
              {page.value.next_before && (
                <PressLink
                  search={{
                    section: 'archive',
                    before: page.value.next_before,
                  }}
                >
                  Older editions →
                </PressLink>
              )}
            </div>
          </>
        )}
      </LoadingRegion>
    </section>
  )
}
