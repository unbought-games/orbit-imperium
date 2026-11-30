import { useCallback, useEffect, useRef, useState } from 'react'
import { useStore } from 'zustand'
import { useGameScreen } from '../../shell/screen-context'
import { MailProblem, mailCondition } from '../social/mail-problem'
import { applyInboxWork } from '../social/inbox-management'

export function ApplicationReadReceipt({
  application,
}: {
  application: string
}) {
  const { model } = useGameScreen()
  const unread = useStore(model.store, (state) =>
    state.mailbox?.applicationNotices?.some(
      (n) => n.id === application && !n.read,
    ),
  )
  const attempted = useRef(false)
  const [error, setError] = useState('')
  const acknowledge = useCallback(async () => {
    if (!unread || attempted.current || document.hidden) return
    attempted.current = true
    setError('')
    try {
      await applyInboxWork(model, {
        action: 'read',
        reports: [],
        messages: [{ type: 'ReadApplication', application }],
      })
    } catch (cause) {
      setError(mailCondition(cause))
    }
  }, [model, application, unread])
  useEffect(() => {
    void acknowledge()
    document.addEventListener('visibilitychange', acknowledge)
    return () => document.removeEventListener('visibilitychange', acknowledge)
  }, [acknowledge])
  return unread && error ? (
    <MailProblem
      message="The application opened, but its read status couldn’t be saved."
      site="MAIL-APPLICATION-READ"
      operation={`Mark application ${application} as read`}
      condition={error}
      retry={() => {
        attempted.current = false
        void acknowledge()
      }}
    />
  ) : null
}
