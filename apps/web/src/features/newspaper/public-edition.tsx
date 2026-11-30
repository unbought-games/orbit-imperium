import { useCallback, useEffect } from 'react'
import { listEditions, readEdition } from '../../adapters/newspaper'
import { LoadingRegion } from '../../ui/loading-region'
import { useRead } from './data'
import { PressProblem } from './controls'
import { Masthead } from './editorial'
import { FrontPage } from './edition'
import styles from './newspaper.module.css'

export function PublicEdition({
  universe,
  id,
}: {
  universe: string
  id: string
}) {
  const issue = useRead(
    useCallback(() => readEdition(universe, id), [universe, id]),
    true,
  )
  const latest = useRead(
    useCallback(() => listEditions(universe, undefined, 1), [universe]),
    true,
  )
  const current = latest.value?.editions[0]
  const edition = issue.value
  useEffect(() => {
    if (edition)
      document.title = edition.masthead + ' · Edition No. ' + edition.number
  }, [edition])
  return (
    <main className={styles.publicPage}>
      <a className={styles.brand} href="/">
        Orbit Imperium
      </a>
      <LoadingRegion
        loading={issue.loading && !edition}
        label="Opening edition"
      >
        {issue.error ? (
          <PressProblem
            operation="Read public edition"
            message="This edition couldn’t be opened. Check the link or try again."
            error={issue.error}
            retry={issue.refresh}
          />
        ) : null}
        {latest.error && edition ? (
          <PressProblem
            operation="Check latest edition"
            message="The latest edition couldn’t be checked. Try again."
            error={latest.error}
            retry={latest.refresh}
          />
        ) : null}
        {edition && (
          <div className={styles.sheet}>
            <Masthead
              issue={edition}
              name={edition.masthead}
              archived={!!current && edition.number < current.number}
            />
            <FrontPage edition={edition} universe={universe} publicReader />
          </div>
        )}
      </LoadingRegion>
    </main>
  )
}
