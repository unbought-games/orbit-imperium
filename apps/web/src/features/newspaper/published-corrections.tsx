import { InlineCopy } from './markdown'
import { useCallback } from 'react'
import { readCorrections } from '../../adapters/newspaper'
import { PressLink, PressProblem } from './controls'
import { useRead } from './data'
import { clippingPath, type PrintedClipping } from './model'
import styles from './newspaper.module.css'

export function PublishedCorrections({
  universe,
  clipping,
  publicReader,
  initial,
}: {
  universe: string
  clipping: string
  initial?: PrintedClipping['corrections']
  publicReader: boolean
}) {
  const corrections = useRead(
    useCallback(
      () => readCorrections(universe, clipping),
      [universe, clipping],
    ),
    false,
    initial,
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
              <a href={clippingPath(universe, id)}>
                <InlineCopy>{headline}</InlineCopy>
              </a>
            ) : (
              <PressLink search={{ section: 'article', clipping: id }}>
                <InlineCopy>{headline}</InlineCopy>
              </PressLink>
            )}
          </li>
        ))}
      </ul>
    </aside>
  )
}
