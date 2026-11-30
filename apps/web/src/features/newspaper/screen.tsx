import { useSearch } from '@tanstack/react-router'
import { useGameScreen } from '../../shell/screen-context'
import { PressLink } from './controls'
import { usePress } from './data'
import { Reader, ArticleReader, Archive } from './edition'
import { TipForm, Advertising } from './participation'
import { PressInbox } from './inbox'
import { pressSearch, type PressSearch } from './model'
import styles from './newspaper.module.css'
const sections: [PressSearch['section'], string][] = [
  [undefined, 'Front page'],
  ['archive', 'Archive'],
  ['tip', 'Send a tip'],
  ['advertise', 'Place an ad'],
  ['inbox', 'Press mail'],
]
export function NewspaperScreen() {
  const search = pressSearch(useSearch({ strict: false }))
  const { view } = useGameScreen()
  const press = usePress()
  if (!press) return null
  const { section, clipping } = search
  return (
    <div className={styles.reader} key={view.binding.player}>
      <nav className={styles.sections} aria-label="Newspaper sections">
        {sections.map(([tab, label]) => (
          <PressLink
            key={label}
            search={{ section: tab }}
            aria-current={
              tab === section || (!tab && section === 'article')
                ? 'page'
                : undefined
            }
          >
            {label}
            {tab === 'inbox' && press.desk.value?.unread
              ? ' (' + press.desk.value.unread + ')'
              : ''}
          </PressLink>
        ))}
      </nav>
      <div
        className={
          section && section !== 'article' ? styles.desk : styles.sheet
        }
      >
        {section === 'archive' ? (
          <Archive before={search.before} />
        ) : section === 'tip' ? (
          <TipForm
            key={[clipping, search.report, search.context].join(':')}
            search={search}
          />
        ) : section === 'advertise' ? (
          <Advertising key={clipping} clipping={clipping} />
        ) : section === 'inbox' ? (
          <PressInbox before={search.before} />
        ) : section === 'article' && clipping ? (
          <ArticleReader key={clipping} id={clipping} />
        ) : (
          <Reader edition={search.edition} />
        )}
      </div>
    </div>
  )
}
