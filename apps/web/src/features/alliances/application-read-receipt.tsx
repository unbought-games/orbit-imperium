import { useCallback, useEffect, useRef, useState } from 'react'
import { sameBinding } from '../../client-model/commands'
import { useStore } from 'zustand'
import { useGameScreen } from '../../shell/screen-context'
import { MailProblem, mailCondition } from '../social/mail-problem'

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
      const binding = model.binding
      const command_id = await model.newCommandId()
      if (!binding || !model.binding || !sameBinding(binding, model.binding))
        throw Error('Inbox membership changed')
      const result = await model.socialCommand({
        command_id,
        action: { type: 'ReadApplication', application },
      })
      if (!result) throw Error('ReadApplication was not confirmed')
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
