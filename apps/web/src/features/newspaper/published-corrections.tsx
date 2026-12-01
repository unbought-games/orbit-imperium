import { useCallback } from 'react'
import { readCorrections } from '../../adapters/newspaper'
import { PressLink, PressProblem } from './controls'
import { useRead } from './data'
import { clippingPath } from './model'
import styles from './newspaper.module.css'

export function PublishedCorrections({
  universe,
  clipping,
  publicReader,
}: {
  universe: string
  clipping: string
  publicReader: boolean
}) {
  const corrections = useRead(
    useCallback(
      () => readCorrections(universe, clipping),
      [universe, clipping],
    ),
  )
  if (corrections.error)
    return (
      <PressProblem
        operation="Read published corrections"
        error={corrections.error}
        message="Corrections to this article couldn’t load. Try again."
        retry={corrections.refresh}
      />
    )
  if (!corrections.value?.length) return null
  return (
    <aside className={styles.corrections} aria-label="Published corrections">
      <h3>
        {corrections.value.length === 1
          ? 'Published correction'
          : 'Published corrections'}
      </h3>
      <ul>
        {corrections.value.map(({ id, headline }) => (
          <li key={id}>
            {publicReader ? (
              <a href={clippingPath(universe, id)}>{headline}</a>
            ) : (
              <PressLink search={{ section: 'article', clipping: id }}>
                {headline}
              </PressLink>
            )}
          </li>
        ))}
      </ul>
    </aside>
  )
}
