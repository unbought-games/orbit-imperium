import { useCallback, useRef, useState } from 'react'
import { definiteMutationResponse } from '../../client-model/command-window'
import type { Coordinator } from '../../client-model/coordinator'
import { mailCondition } from './mail-problem'

type NoticeCommand =
  | 'ReadPressNotice'
  | 'HidePressNotice'
  | 'RestorePressNotice'

/** Retry an uncertain delivery preference with the same bound command ID. */
export function useNoticeCommand(
  model: Coordinator,
  type: NoticeCommand,
  notice: string,
) {
  const pending = useRef<{ type: NoticeCommand; id: string } | null>(null)
  const locked = useRef(false)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const send = useCallback(async () => {
    if (locked.current) return false
    locked.current = true
    setBusy(true)
    setError('')
    try {
      if (pending.current?.type !== type)
        pending.current = { type, id: await model.newCommandId() }
      const result = await model.socialCommand({
        command_id: pending.current.id,
        action: { type, notice },
      })
      if (!result) throw Error(type + ' was not confirmed')
      pending.current = null
      return true
    } catch (cause) {
      if (definiteMutationResponse(cause)) pending.current = null
      setError(mailCondition(cause))
      return false
    } finally {
      locked.current = false
      setBusy(false)
    }
  }, [model, type, notice])
  return { send, busy, error }
}
