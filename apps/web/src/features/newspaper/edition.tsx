import { InlineCopy } from './markdown'
import { useCallback, useRef } from 'react'
import { useLocation } from '@tanstack/react-router'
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
import { ReaderLink, type ReaderContext } from './author-link'
import { PrintPosition } from './print-position'
import { ReaderFeedback, useArticleFeedback } from './reader-feedback'
import { StorySection } from './story-section'
import { Byline } from './byline'
import { GamePaper } from './paper-frame'
import { ClippingBody, Photograph } from './editorial'
import { useRead, usePress } from './data'
import {
  pressArt,
  pressDate,
  isRehearsalEdition,
  type Clipping,
  type Ad,
  type Edition,
} from './model'
import styles from './newspaper.module.css'

function StoryTeaser({
  story,
  lead = false,
  ...reader
}: ReaderContext & {
  story: Clipping
  lead?: boolean
}) {
  const search = {
    section: 'article' as const,
    clipping: story.id,
    edition: story.edition,
  }
  return (
    <article className={lead ? styles.lead : styles.teaser}>
      <StorySection story={story} {...reader} />
      <h3>
        <ReaderLink {...reader} to={search}>
          <InlineCopy>{story.headline}</InlineCopy>
        </ReaderLink>
      </h3>
      {story.dek && (
        <p className={styles.dek}>
          <InlineCopy>{story.dek}</InlineCopy>
        </p>
      )}
      <Byline story={story} {...reader} />
      {story.image && <Photograph image={story.image} />}
    </article>
  )
}
function AdCopy({
  ad,
  credit,
  contact = false,
}: {
  ad: Ad
  credit: string
  contact?: boolean
}) {
  const src = pressArt(ad.artwork)
  return (
    <>
      <span className={styles.kicker}>
        {ad.kind === 'Display' ? 'Advertisement' : 'Classified'}
      </span>
      {src && <img src={src} alt="" />}
      <strong>{ad.headline}</strong>
      <span>{ad.body}</span>
      <small>
        {credit} {contact && <ArrowUpRight size={14} />}
      </small>
    </>
  )
}
function PublicAd({ ad, universe }: { ad: Ad; universe: string }) {
  return (
    <div className={styles.adPlacement}>
      <div className={styles.ad}>
        <AdCopy ad={ad} credit={'Placed by ' + ad.author_name} />
      </div>
      {ad.clipping && (
        <ReaderLink
          publicReader
          universe={universe}
          to={{ section: 'article', clipping: ad.clipping }}
          className={styles.responseLink}
        >
          Read the clipping this ad answers
        </ReaderLink>
      )}
    </div>
  )
}
function PrintedAd({ ad }: { ad: Ad }) {
  const { view, universeName, body } = useGameScreen()
  const { drafts } = useMailSession()
  const mine = view.binding.player === ad.author
  const copy = (
    <AdCopy
      ad={ad}
      credit={mine ? 'Placed by you' : 'Message ' + ad.author_name}
      contact={!mine}
    />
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
export function FrontPage({
  edition,
  ...reader
}: ReaderContext & { edition: Edition }) {
  const [lead, ...others] = edition.articles
  return (
    <PrintPosition record={edition}>
      <div className={styles.columns}>
        <div>
          {lead && <StoryTeaser story={lead} lead {...reader} />}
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
            <StoryTeaser key={story.id} story={story} {...reader} />
          ))}
          {edition.ads
            .slice(0, 1)
            .map((ad) =>
              reader.publicReader ? (
                <PublicAd key={ad.id} ad={ad} universe={reader.universe} />
              ) : (
                <PrintedAd key={ad.id} ad={ad} />
              ),
            )}
        </div>
      </div>
      {(others.length > 2 || edition.ads.length > 1) && (
        <section
          className={styles.moreStories}
          aria-label="More in this edition"
        >
          {others.slice(2).map((story) => (
            <StoryTeaser key={story.id} story={story} {...reader} />
          ))}
          {edition.ads
            .slice(1)
            .map((ad) =>
              reader.publicReader ? (
                <PublicAd key={ad.id} ad={ad} universe={reader.universe} />
              ) : (
                <PrintedAd key={ad.id} ad={ad} />
              ),
            )}
        </section>
      )}
    </PrintPosition>
  )
}
export function Reader({ edition }: { edition?: string }) {
  const { view } = useGameScreen()
  const { latest } = usePress()!
  const current = latest.value?.editions[0]
  const id = edition ?? current?.id
  const universe = view.binding.universe
  const load = useCallback(() => readEdition(universe, id!), [universe, id])
  const result = useRead(id ? load : null, true)
  const summary = result.value ?? (current?.id === id ? current : undefined)
  const failure = result.error || latest.error
  return (
    <GamePaper issue={summary} reading>
      <LoadingRegion
        label="Loading the edition"
        loading={!summary && (result.loading || (!edition && latest.loading))}
      >
        {failure ? (
          <PressProblem
            operation={result.error ? 'Read edition' : 'Check latest edition'}
            message={
              result.error
                ? 'The edition couldn’t load. Try again.'
                : 'The latest edition couldn’t be checked. Try again.'
            }
            error={failure}
            retry={result.error ? result.refresh : latest.refresh}
          />
        ) : null}
        {result.value ? (
          <FrontPage edition={result.value} universe={universe} />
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
    </GamePaper>
  )
}
export function ArticleReader({ id }: { id: string }) {
  const feedback = useRef<HTMLElement>(null)
  const openFeedback = useLocation({
    select: (location) => location.hash === 'reader-feedback',
  })
  const { view } = useGameScreen()
  const u = view.binding.universe
  const story = useRead(
    useCallback(() => readClipping(u, id), [u, id]),
    true,
  )
  const eid = story.value?.edition
  const load = useCallback(() => readEdition(u, eid!), [u, eid])
  const issue = useRead(eid ? load : null, true)
  // Start both reads together. Don't replace selectable names with links
  // halfway through a reader's first selection. Errors still leave copy readable.
  const feedbackRead = useArticleFeedback(id)
  const awaitingNames = story.value?.body.includes('`') && !feedbackRead.settled
  const clip = awaitingNames ? undefined : story.value
  return (
    <GamePaper issue={issue.value} section="article" reading>
      {issue.error ? (
        <PressProblem
          operation="Read clipping edition"
          error={issue.error}
          message="Edition details couldn’t load."
          retry={issue.refresh}
        />
      ) : null}
      <LoadingRegion
        loading={(story.loading || !!awaitingNames) && !clip}
        label="Opening clipping"
        initialFocusRef={openFeedback ? feedback : undefined}
        initialFocusScroll="center"
      >
        {story.error ? (
          <PressProblem
            operation="Read clipping"
            message="This clipping couldn’t be opened. Try again."
            error={story.error}
            retry={story.refresh}
          />
        ) : null}
        {clip && (
          <ClippingBody
            story={{
              ...clip,
              mentions: feedbackRead.value?.mentions ?? clip.mentions,
            }}
            universe={u}
            edition={issue.value}
          >
            {clip.corrects && (
              <PressLink
                search={{ section: 'article', clipping: clip.corrects }}
              >
                Read the original clipping
              </PressLink>
            )}
            <ReaderFeedback
              read={feedbackRead}
              ref={feedback}
              key={id}
              story={clip}
              universe={u}
            >
              <PressLink
                className={styles.articleAction}
                search={{ section: 'tip', clipping: id }}
              >
                They got this wrong
              </PressLink>
              <PressLink
                className={styles.articleAction}
                search={{ section: 'advertise', clipping: id }}
              >
                Place a response ad
              </PressLink>
            </ReaderFeedback>
          </ClippingBody>
        )}
      </LoadingRegion>
    </GamePaper>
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
      <PressLink className={styles.staffLink} search={{ section: 'staff' }}>
        Staff archive <ArrowUpRight size={16} aria-hidden="true" />
      </PressLink>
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
                  No. {issue.number} · {pressDate(issue.published_at)} UTC
                  {isRehearsalEdition(issue) ? ' · Time-advanced edition' : ''}
                </small>
                <strong>
                  <InlineCopy>{issue.headline}</InlineCopy>
                </strong>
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
