import { useEffect, useRef } from 'react'
import { useStore } from 'zustand'
import { Megaphone, ArrowRight } from 'lucide-react'
import { useMailSession } from './social-session'
import { useGameScreen } from '../../shell/screen-context'
import { Composer } from './composer'
import { MailProblem } from './mail-problem'
import styles from './mailbox.module.css'

export function CircularRecipient({ choose }: { choose: () => void }) {
  const { controller } = useMailSession()
  const alliance = useStore(controller.store, (s) => s.alliance)
  useEffect(() => {
    void controller.loadAlliance()
  }, [controller])
  return alliance?.permissions.includes('SendCircular') ? (
    <button type="button" className={styles.recipient} onClick={choose}>
      <Megaphone size={16} />
      Circular to [{alliance.summary.tag}]<ArrowRight size={16} />
    </button>
  ) : null
}
export function CircularDraft({
  sent,
  banned,
}: {
  sent: () => void
  banned?: boolean
}) {
  const { controller, drafts } = useMailSession()
  const { model } = useGameScreen()
  const { alliance, pending, busy, error } = useStore(controller.store)
  const input = useRef<HTMLTextAreaElement>(null)
  const attempted = useRef(false)
  const mounted = useRef(false)
  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])
  const finish = () => {
    void model.refreshMailbox().catch(() => {})
    if (mounted.current) sent()
  }
  if (!alliance?.permissions.includes('SendCircular'))
    return <p>Alliance circulars are unavailable for this account.</p>
  const target = alliance.summary.id
  const send = async (action: Parameters<typeof controller.run>[0]) => {
    attempted.current = true
    const ok = await controller.run(action)
    if (ok) finish()
    return ok
  }
  const canRetry =
    pending?.action.type === 'Circular' && pending.action.alliance === target
  if (pending && !canRetry)
    return (
      <p role="status">
        Finish the pending action in your inbox before sending an alliance
        circular.
      </p>
    )
  return (
    <>
      <p>
        To all members of <strong>{alliance.summary.name}</strong>
      </p>
      <Composer
        inputRef={input}
        focusOnMount
        kind="Circular"
        target={target}
        body={drafts.get(target)}
        setBody={(value) => drafts.set(target, value)}
        busy={!!banned || busy || !!pending}
        run={send}
      />
      {((attempted.current && error) || (canRetry && !busy)) && (
        <MailProblem
          site="MAIL-CIRCULAR-SEND"
          operation="Send an alliance circular"
          condition={
            error || 'An earlier message command is awaiting confirmation.'
          }
          message={
            canRetry
              ? 'Delivery is unconfirmed. Retry to check your circular.'
              : 'The circular couldn’t be sent. Review your draft and try again.'
          }
          label={pending ? 'Retry delivery' : 'Review draft'}
          retry={() => {
            if (pending)
              void controller.retry().then((ok) => {
                if (ok && canRetry) finish()
              })
            else input.current?.focus()
          }}
        />
      )}
    </>
  )
}
