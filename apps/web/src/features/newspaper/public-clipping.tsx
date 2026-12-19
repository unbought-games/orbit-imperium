import { printedText } from './printed-text'
import { useCallback, useEffect } from 'react'
import { readClipping, readEdition } from '../../adapters/newspaper'
import { LoadingRegion } from '../../ui/loading-region'
import { PressProblem } from './controls'
import { ClippingBody, PublicationCredit, ArticleActions } from './editorial'
import { useRead } from './data'
import {
  clippingPath,
  paperName,
  type EditionSummary,
  type PrintedClipping,
} from './model'
import styles from './newspaper.module.css'
export function PublicClipping({
  universe,
  id,
  initial,
}: {
  universe: string
  id: string
  initial?: PrintedClipping
}) {
  const story = useRead(
    useCallback(
      () => readClipping(universe, id, { publicMentions: true }),
      [universe, id],
    ),
    true,
    initial?.story,
  )
  const eid = story.value?.edition
  const load = useCallback(() => readEdition(universe, eid!), [universe, eid])
  const edition = useRead<EditionSummary>(
    eid ? load : null,
    true,
    initial?.issue,
  )
  useEffect(() => {
    if (story.value && edition.value)
      document.title =
        printedText(story.value.headline) + ' · ' + edition.value.masthead
  }, [story.value, edition.value])
  return (
    <main className={styles.publicPage}>
      <a href="/" className={styles.brand}>
        Orbit Imperium
      </a>
      <LoadingRegion
        loading={!story.value && story.loading}
        label="Opening clipping"
      >
        {story.error ? (
          <PressProblem
            operation="Open public clipping"
            error={story.error}
            message="This page is unavailable. Check the link or try again."
            retry={story.refresh}
          />
        ) : null}
        {story.value && (
          <div className={styles.sheet}>
            <PublicationCredit
              issue={edition.value}
              name={paperName(edition.value?.masthead)}
            />
            {edition.error ? (
              <PressProblem
                operation="Read clipping edition"
                error={edition.error}
                message="Edition details couldn’t load."
                retry={edition.refresh}
              />
            ) : null}
            <ClippingBody
              story={story.value}
              universe={universe}
              edition={edition.value}
              publicReader
              initialCorrections={initial?.corrections}
            >
              {story.value.corrects && (
                <a href={clippingPath(universe, story.value.corrects)}>
                  Read the original clipping
                </a>
              )}
              <ArticleActions universe={universe} id={id}>
                <a
                  href={
                    '/u/' +
                    encodeURIComponent(universe) +
                    '/newspaper?' +
                    new URLSearchParams({
                      section: 'article',
                      clipping: id,
                      edition: story.value.edition,
                    }) +
                    '#reader-feedback'
                  }
                  className={styles.articleAction}
                >
                  Give feedback in game
                </a>
              </ArticleActions>
            </ClippingBody>
          </div>
        )}
      </LoadingRegion>
    </main>
  )
}
