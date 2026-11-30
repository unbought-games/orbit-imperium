import { useCallback, useEffect } from 'react'
import { readClipping, readEdition } from '../../adapters/newspaper'
import { LoadingRegion } from '../../ui/loading-region'
import { PressProblem } from './controls'
import { ClippingBody, PublicationCredit, ShareClipping } from './editorial'
import { useRead } from './data'
import { clippingPath, paperName } from './model'
import styles from './newspaper.module.css'
export function PublicClipping({
  universe,
  id,
}: {
  universe: string
  id: string
}) {
  const story = useRead(
    useCallback(() => readClipping(universe, id), [universe, id]),
    true,
  )
  const eid = story.value?.edition
  const load = useCallback(() => readEdition(universe, eid!), [universe, eid])
  const edition = useRead(eid ? load : null, true)
  useEffect(() => {
    if (story.value && edition.value)
      document.title = story.value.headline + ' · ' + edition.value.masthead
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
              issueNumber={edition.value?.number}
              publicReader
            >
              {story.value.corrects && (
                <a href={clippingPath(universe, story.value.corrects)}>
                  Read the original clipping
                </a>
              )}
              <ShareClipping universe={universe} id={id} />
            </ClippingBody>
          </div>
        )}
      </LoadingRegion>
    </main>
  )
}
