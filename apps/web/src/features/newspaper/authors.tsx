import { InlineCopy } from './markdown'
import { useCallback } from 'react'
import type { components } from '../../contracts'
import { listAuthors, readAuthor } from '../../adapters/newspaper'
import { LoadingRegion } from '../../ui/loading-region'
import { PressProblem } from './controls'
import { useRead } from './data'
import { ReaderLink, type ReaderContext } from './author-link'
import styles from './newspaper.module.css'

const dateFormat = new Intl.DateTimeFormat('en', {
  day: 'numeric',
  month: 'short',
  year: 'numeric',
  timeZone: 'UTC',
})
function DateLine({ at }: { at: number }) {
  return (
    <time dateTime={new Date(at).toISOString()}>{dateFormat.format(at)}</time>
  )
}
const desks: Record<string, string> = {
  editor: 'Office of the editor',
  salvage: 'Salvage desk',
  diplomacy: 'Diplomacy desk',
  community: 'Community desk',
}
const deskName = (desk: string) => desks[desk] ?? desk
type Author = components['schemas']['PressAuthor']
function CareerDates({ author }: { author: Author }) {
  return (
    <>
      {author.hired_at != null && (
        <>
          Joined <DateLine at={author.hired_at} />
        </>
      )}
      {author.dismissed_at != null && (
        <>
          {author.hired_at != null && ' · '}Dismissed{' '}
          <DateLine at={author.dismissed_at} />
        </>
      )}
    </>
  )
}
export function AuthorPage({
  id,
  cursor,
  ...reader
}: ReaderContext & { id: string; cursor?: string }) {
  const universe = reader.universe
  const result = useRead(
    useCallback(() => readAuthor(universe, id, cursor), [universe, id, cursor]),
  )
  const profile = result.value
  const author = profile?.author
  return (
    <section className={styles.authorPage}>
      <ReaderLink
        {...reader}
        className={styles.backlink}
        to={{ section: 'staff' }}
      >
        ← Staff archive
      </ReaderLink>
      <LoadingRegion
        loading={result.loading && !profile}
        label="Loading author profile"
      >
        {result.error ? (
          <PressProblem
            operation="Read author profile"
            error={result.error}
            message="This author profile couldn’t load. Check the link or try again."
            retry={result.refresh}
          />
        ) : null}
        {profile && author && (
          <>
            <header className={styles.authorIntro}>
              <div className={styles.kicker}>{deskName(author.desk)}</div>
              <h2>{author.byline}</h2>
              {author.bio && <p className={styles.authorBio}>{author.bio}</p>}
            </header>
            {(author.hired_at != null ||
              author.dismissed_at != null ||
              author.personnel_clipping ||
              author.predecessor ||
              author.successor) && (
              <section className={styles.career}>
                <h3>Newsroom career</h3>
                {(author.hired_at != null || author.dismissed_at != null) && (
                  <p>
                    <CareerDates author={author} />
                  </p>
                )}
                {author.dismissal_reason && <p>{author.dismissal_reason}</p>}
                {author.personnel_clipping && (
                  <ReaderLink
                    {...reader}
                    to={{
                      section: 'article',
                      clipping: author.personnel_clipping,
                    }}
                  >
                    Read the personnel notice
                  </ReaderLink>
                )}
                {author.predecessor && (
                  <p>
                    Preceded by{' '}
                    <ReaderLink
                      {...reader}
                      to={{ section: 'author', author: author.predecessor.id }}
                    >
                      {author.predecessor.byline}
                    </ReaderLink>
                  </p>
                )}
                {author.successor && (
                  <p>
                    Succeeded by{' '}
                    <ReaderLink
                      {...reader}
                      to={{ section: 'author', author: author.successor.id }}
                    >
                      {author.successor.byline}
                    </ReaderLink>
                  </p>
                )}
              </section>
            )}
            <section className={styles.authorWork}>
              <h3>
                Published work{' '}
                <span>({author.article_count.toLocaleString()})</span>
              </h3>
              {profile.articles.map((article) => (
                <ReaderLink
                  {...reader}
                  key={article.id}
                  className={styles.workRow}
                  to={{ section: 'article', clipping: article.id }}
                >
                  <small>
                    <DateLine at={article.published_at} /> · {article.section}
                  </small>
                  <strong>
                    <InlineCopy>{article.headline}</InlineCopy>
                  </strong>
                  {article.dek && (
                    <span>
                      <InlineCopy>{article.dek}</InlineCopy>
                    </span>
                  )}
                </ReaderLink>
              ))}
              {!profile.articles.length && (
                <p>
                  {cursor
                    ? 'No more articles on file.'
                    : 'No articles have been published under this byline.'}
                </p>
              )}
              <div className={styles.pager}>
                {cursor && (
                  <ReaderLink
                    {...reader}
                    to={{ section: 'author', author: id }}
                  >
                    Newest articles
                  </ReaderLink>
                )}
                {profile.next_before && (
                  <ReaderLink
                    {...reader}
                    to={{
                      section: 'author',
                      author: id,
                      cursor: profile.next_before,
                    }}
                  >
                    Older articles →
                  </ReaderLink>
                )}
              </div>
            </section>
          </>
        )}
      </LoadingRegion>
    </section>
  )
}
export function StaffArchive({
  cursor,
  ...reader
}: ReaderContext & { cursor?: string }) {
  const universe = reader.universe
  const result = useRead(
    useCallback(() => listAuthors(universe, cursor), [universe, cursor]),
  )
  const directory = result.value
  return (
    <section className={styles.authorPage}>
      <h2>Staff archive</h2>
      <LoadingRegion
        label="Loading the staff archive"
        loading={result.loading && !directory}
      >
        {result.error ? (
          <PressProblem
            operation="Read staff archive"
            error={result.error}
            message="The staff archive couldn’t load. Try again."
            retry={result.refresh}
          />
        ) : null}
        {directory && (
          <>
            {directory.authors.map((author) => (
              <ReaderLink
                key={author.id}
                {...reader}
                className={styles.staffRow}
                to={{ section: 'author', author: author.id }}
              >
                <span>
                  <strong>{author.byline}</strong>
                  <small>
                    {deskName(author.desk)} · {author.article_count}{' '}
                    {author.article_count === 1 ? 'article' : 'articles'}
                  </small>
                </span>
                <small>
                  {author.kind === 'staff' ? (
                    <CareerDates author={author} />
                  ) : author.kind === 'desk' ? (
                    'House byline'
                  ) : (
                    'Archived byline'
                  )}
                </small>
              </ReaderLink>
            ))}
            {!directory.authors.length && <p>No bylines on file.</p>}
            <div className={styles.pager}>
              {cursor && (
                <ReaderLink {...reader} to={{ section: 'staff' }}>
                  First page
                </ReaderLink>
              )}
              {directory.next_before && (
                <ReaderLink
                  {...reader}
                  to={{ section: 'staff', cursor: directory.next_before }}
                >
                  More staff →
                </ReaderLink>
              )}
            </div>
          </>
        )}
      </LoadingRegion>
    </section>
  )
}
