import { Navigate, useSearch } from '@tanstack/react-router'
import { useGameScreen } from '../../shell/screen-context'
import { usePress } from './data'
import { Reader, ArticleReader, Archive } from './edition'
import { CategoryPage } from './category'
import { TipForm, Advertising } from './participation'
import { routeTarget } from '../../shell/route-target'
import { GamePaper } from './paper-frame'
import { AuthorPage, StaffArchive } from './authors'
import { pressSearch } from './model'
import styles from './newspaper.module.css'

export function NewspaperScreen() {
  const search = pressSearch(useSearch({ strict: false }))
  const { view, universeName, body } = useGameScreen()
  const press = usePress()
  if (!press) return null
  const { section, clipping, author, cursor } = search
  let content
  switch (section) {
    case 'category':
      content = search.category ? (
        <CategoryPage
          name={search.category}
          cursor={cursor}
          universe={view.binding.universe}
        />
      ) : (
        <Archive before={undefined} />
      )
      break
    case 'archive':
      content = <Archive before={search.before} />
      break
    case 'staff':
      content = (
        <StaffArchive universe={view.binding.universe} cursor={cursor} />
      )
      break
    case 'author':
      content = author ? (
        <AuthorPage
          universe={view.binding.universe}
          id={author}
          cursor={cursor}
        />
      ) : (
        <StaffArchive universe={view.binding.universe} cursor={cursor} />
      )
      break
    case 'tip':
      content = (
        <TipForm
          key={[clipping, search.report, search.context].join(':')}
          search={search}
        />
      )
      break
    case 'advertise':
      content = <Advertising key={clipping} clipping={clipping} />
      break
    case 'inbox':
      return (
        <Navigate
          {...routeTarget(universeName, 'messages', body?.id)}
          search={search.notice ? { notice: search.notice } : {}}
          replace
        />
      )
  }
  return (
    <div className={styles.reader} key={view.binding.player}>
      {content ? (
        <GamePaper
          issue={press.latest.value?.editions[0]}
          section={section}
          reading={
            section === 'author' ||
            section === 'staff' ||
            section === 'category'
          }
        >
          {content}
        </GamePaper>
      ) : section === 'article' && clipping ? (
        <ArticleReader key={clipping} id={clipping} />
      ) : (
        <Reader edition={search.edition} />
      )}
    </div>
  )
}
