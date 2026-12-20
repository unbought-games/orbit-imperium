import { InlineCopy } from './markdown'
import { useCallback } from 'react'
import { listSectionArticles } from '../../adapters/newspaper'
import { LoadingRegion } from '../../ui/loading-region'
import { ReaderLink, type ReaderContext } from './author-link'
import { useRead } from './data'
import { PressProblem } from './controls'
import styles from './newspaper.module.css'

export function CategoryPage({
  name,
  cursor,
  ...reader
}: ReaderContext & { name: string; cursor?: string }) {
  const universe = reader.universe
  const page = useRead(
    useCallback(
      () => listSectionArticles(universe, name, cursor),
      [universe, name, cursor],
    ),
  )
  const index = { section: 'category' as const, category: name }
  return (
    <section className={styles.authorPage}>
      <h2>{name}</h2>
      <LoadingRegion
        loading={page.loading && !page.value}
        label="Loading section archive"
      >
        {page.error ? (
          <PressProblem
            operation="Load newspaper section"
            error={page.error}
            message="This section couldn’t load. Try again."
            retry={page.refresh}
          />
        ) : null}
        {page.value && (
          <>
            {!page.value.items.length && <p>No stories on file.</p>}
            {page.value.items.map((article) => (
              <ReaderLink
                {...reader}
                key={article.id}
                className={styles.workRow}
                to={{
                  section: 'article',
                  clipping: article.id,
                  edition: article.edition,
                }}
              >
                <small>
                  Edition No. {article.edition_number} · {article.byline}
                </small>
                <strong>
                  <InlineCopy>{article.headline}</InlineCopy>
                </strong>
              </ReaderLink>
            ))}
            <div className={styles.pager}>
              {cursor && (
                <ReaderLink {...reader} to={index}>
                  Newest stories
                </ReaderLink>
              )}
              {page.value.next_before && (
                <ReaderLink
                  {...reader}
                  to={{ ...index, cursor: page.value.next_before }}
                >
                  Older stories →
                </ReaderLink>
              )}
            </div>
          </>
        )}
      </LoadingRegion>
    </section>
  )
}
