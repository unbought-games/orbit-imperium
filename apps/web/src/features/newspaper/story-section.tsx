import { ArrowLeft } from 'lucide-react'
import { ReaderLink, type ReaderContext } from './author-link'
import { PressLink } from './controls'
import { editionPath, type Clipping, type EditionSummary } from './model'
import styles from './newspaper.module.css'

export function StorySection({
  story,
  edition,
  inArticle = false,
  ...reader
}: ReaderContext & {
  story: Clipping
  edition?: EditionSummary
  inArticle?: boolean
}) {
  const backLabel = edition
    ? `Back to edition No. ${edition.number}`
    : 'Back to edition'
  const name = story.section.trim()
  return (
    <div className={styles.storySection}>
      {inArticle &&
        (reader.publicReader ? (
          <a
            className={styles.editionBack}
            href={editionPath(reader.universe, story.edition)}
            aria-label={backLabel}
            title={backLabel}
          >
            <ArrowLeft size={16} aria-hidden="true" />
          </a>
        ) : (
          <PressLink
            className={styles.editionBack}
            search={{ edition: story.edition }}
            aria-label={backLabel}
            title={backLabel}
          >
            <ArrowLeft size={16} aria-hidden="true" />
          </PressLink>
        ))}
      <ReaderLink
        {...reader}
        className={styles.sectionLink}
        to={{ section: 'category', category: name }}
      >
        {name}
      </ReaderLink>
    </div>
  )
}
