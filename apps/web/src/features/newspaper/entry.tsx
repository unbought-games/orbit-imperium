import { useSearch } from '@tanstack/react-router'
import { ArrowRight, Newspaper, Send } from 'lucide-react'
import { useGameScreen } from '../../shell/screen-context'
import { pageTitles } from '../../shell/navigation-model'
import { usePress } from './data'
import { PressLink } from './controls'
import styles from './newspaper.module.css'
export function NewspaperLead() {
  const press = usePress()
  const lead = press?.latest.value?.editions[0]
  if (!lead) return null
  return (
    <PressLink className={styles.leadStrip} search={{ edition: lead.id }}>
      <Newspaper size={24} aria-hidden="true" />
      <span>
        <small>
          {lead.masthead} · No. {lead.number}
        </small>
        <strong>{lead.headline}</strong>
      </span>
      <ArrowRight size={18} aria-hidden="true" />
    </PressLink>
  )
}
export function TipLink({
  context,
  report,
}: {
  context?: string
  report?: string
}) {
  const press = usePress()
  if (!press) return null
  return (
    <PressLink
      className={styles.tipLink}
      search={{ section: 'tip', context, report }}
    >
      <Send size={16} aria-hidden="true" />
      Tip the paper
    </PressLink>
  )
}
export function PageTip() {
  const { route, body } = useGameScreen()
  const location = useSearch({ strict: false })
  const at =
    route.page === 'galaxy'
      ? [
          location.galaxy ?? body?.coordinates.galaxy,
          location.system ?? body?.coordinates.system,
          location.position,
        ]
          .filter(Boolean)
          .join(':')
      : undefined
  if (
    route.page === 'newspaper' ||
    (route.page === 'reports' && route.item) ||
    ['menu', 'settings', 'rewards', 'messages'].includes(route.page)
  )
    return null
  return (
    <footer className={styles.pageTip}>
      <TipLink
        context={[
          pageTitles[route.page],
          at ? '[' + at + ']' : undefined,
          route.item,
        ]
          .filter(Boolean)
          .join(' · ')}
      />
    </footer>
  )
}
export function PressMailLink() {
  const press = usePress()
  if (!press) return null
  const unread = press.desk.value?.unread
  return (
    <PressLink className={styles.tipLink} search={{ section: 'inbox' }}>
      <Newspaper size={16} aria-hidden="true" />
      Press mail{unread ? ' (' + unread + ' unread)' : ''}
    </PressLink>
  )
}
