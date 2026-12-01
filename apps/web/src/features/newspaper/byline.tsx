import { ReaderLink, type ReaderContext } from './author-link'
import type { Clipping } from './model'
import styles from './newspaper.module.css'
export function Byline({
  story,
  ...reader
}: ReaderContext & { story: Clipping }) {
  return (
    <p className={styles.byline}>
      By{' '}
      {story.author_id ? (
        <ReaderLink
          {...reader}
          to={{ section: 'author', author: story.author_id }}
        >
          {story.byline}
        </ReaderLink>
      ) : (
        story.byline
      )}
    </p>
  )
}
