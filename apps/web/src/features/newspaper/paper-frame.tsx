import type { ReactNode } from 'react'
import { useGameScreen } from '../../shell/screen-context'
import { usePress } from './data'
import { PressLink } from './controls'
import { Masthead, PublicationCredit } from './editorial'
import { paperName, type EditionSummary, type PressSearch } from './model'
import styles from './newspaper.module.css'

const sections: [PressSearch['section'], string][] = [
  [undefined, 'Front page'],
  ['archive', 'Archive'],
  ['tip', 'Send a tip'],
  ['advertise', 'Place an ad'],
]
export function GamePaper({
  issue,
  section,
  reading = false,
  children,
}: {
  issue?: EditionSummary
  section?: PressSearch['section']
  reading?: boolean
  children: ReactNode
}) {
  const { universeName } = useGameScreen()
  const { latest } = usePress()!
  const current = latest.value?.editions[0]
  const title = paperName(issue?.masthead ?? current?.masthead, universeName)
  const archived = !!issue && !!current && issue.number < current.number
  const activeSection =
    section === 'author' || section === 'staff' || section === 'category'
      ? 'archive'
      : section === 'article'
        ? undefined
        : section
  return (
    <>
      <nav className={styles.sections} aria-label="Newspaper sections">
        {sections.map(([tab, label]) => (
          <PressLink
            key={label}
            search={{ section: tab }}
            aria-current={tab === activeSection ? 'page' : undefined}
          >
            {label}
          </PressLink>
        ))}
      </nav>
      {reading && (
        <div className={styles.paperHeader}>
          {!section ? (
            <Masthead issue={issue} name={title} archived={archived} />
          ) : (
            <PublicationCredit
              name={title}
              issue={section === 'article' ? issue : undefined}
            />
          )}
        </div>
      )}
      <div className={reading ? styles.sheet : styles.desk}>{children}</div>
    </>
  )
}
