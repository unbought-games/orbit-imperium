import { useCallback } from 'react'
import { listEditions } from '../../adapters/newspaper'
import { PublicationCredit } from './editorial'
import { authorCursor } from './model'
import { LoadingRegion } from '../../ui/loading-region'
import { PressProblem } from './controls'
import { useRead } from './data'
import { AuthorPage, StaffArchive } from './authors'
import styles from './newspaper.module.css'
export function PublicAuthors({
  universe,
  id,
  cursor,
}: {
  universe: string
  id?: string
  cursor?: string
}) {
  const latest = useRead(
    useCallback(() => listEditions(universe, undefined, 1), [universe]),
  )
  return (
    <main className={styles.publicPage}>
      <a href="/" className={styles.brand}>
        Orbit Imperium
      </a>
      <LoadingRegion
        loading={latest.loading && !latest.value}
        label="Opening the newspaper"
      >
        {latest.error ? (
          <PressProblem
            operation="Open newspaper directory"
            error={latest.error}
            message="The publication couldn’t be opened. Try again."
            retry={latest.refresh}
          />
        ) : null}
        {latest.value && (
          <div className={styles.sheet}>
            <PublicationCredit
              name={latest.value?.editions[0]?.masthead || 'The Record'}
            />
            {id ? (
              <AuthorPage
                universe={universe}
                publicReader
                id={id}
                cursor={authorCursor(cursor ?? null)}
              />
            ) : (
              <StaffArchive
                universe={universe}
                publicReader
                cursor={authorCursor(cursor ?? null)}
              />
            )}
          </div>
        )}
      </LoadingRegion>
    </main>
  )
}
