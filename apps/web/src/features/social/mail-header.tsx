import { useLayoutEffect, useRef } from 'react'
import { Search, ListFilter } from 'lucide-react'
import { MailTypeFilter, ContactNavigation } from './category-navigation'
import { isMailScope, type MailFolder } from './mail-folders'
import { Button } from '../../ui/button'
import { InboxActions } from './inbox-actions'
import { Input } from '../../ui/form'
import { useMailSession } from './social-session'
import { ComposeMessage } from './compose-message'
import styles from './mailbox.module.css'

export function MailHeader({
  folder,
  change,
  compose,
  showResults,
  inList,
  reports,
  mark,
  canMark,
}: {
  reports: boolean
  mark?: () => void
  canMark: boolean
  folder: MailFolder
  change: (folder: MailFolder) => void
  compose: (player: string) => void
  showResults: () => void
  inList: boolean
}) {
  const {
    inboxSearch,
    setInboxSearch,
    searchCaret,
    inboxFilter,
    setInboxFilter,
  } = useMailSession()
  const field = useRef<HTMLInputElement>(null)
  useLayoutEffect(() => {
    if (!inList || searchCaret.current === null || !field.current) return
    const caret = searchCaret.current
    searchCaret.current = null
    field.current.focus({ preventScroll: true })
    field.current.setSelectionRange(caret, caret)
  }, [inList, searchCaret])
  function reveal() {
    if (inList) return
    searchCaret.current = field.current?.selectionStart ?? inboxSearch.length
    showResults()
  }
  return (
    <header className={styles.header}>
      <h2 className={styles.mailTitle}>Messages</h2>
      <label className={styles.headerSearch}>
        <Search size={16} aria-hidden="true" />
        <Input
          ref={field}
          data-inbox-search
          type="search"
          aria-label="Search inbox"
          placeholder="Search inbox"
          value={inboxSearch}
          onChange={(event) => {
            setInboxSearch(event.target.value)
            reveal()
          }}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
              event.preventDefault()
              reveal()
            }
          }}
        />
      </label>
      <div className={styles.primaryActions}>
        <ContactNavigation value={folder} onChange={change} />
        <ComposeMessage
          select={compose}
          onCircular={() => change('Circulars')}
        />
      </div>
      <MailTypeFilter value={folder} onChange={change} reports={reports} />
      <div className={styles.utilityActions}>
        <Button
          variant="ghost"
          size="small"
          aria-pressed={inboxFilter === 'unread'}
          onClick={() => {
            setInboxFilter(inboxFilter === 'all' ? 'unread' : 'all')
            if (!inList) change(isMailScope(folder) ? folder : 'Inbox')
          }}
        >
          <ListFilter size={16} />
          Unread
        </Button>
        {(reports || mark) && (
          <InboxActions reports={reports} mark={mark} disabled={!canMark} />
        )}
      </div>
    </header>
  )
}
