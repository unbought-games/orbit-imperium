import { useStore } from 'zustand'
import { useRef, useState } from 'react'
import { toggleReportSelection } from '../report-selection'
import type { MailItem } from './mail-items'
import {
  applyInboxWork,
  inboxWork,
  mailKey,
  type InboxWork,
  type InboxPort,
} from './inbox-management'
import { mailCondition } from './mail-problem'

export function useInboxManagement(model: InboxPort, context: string) {
  const [editing, setEditing] = useState(false)
  const [selected, setSelected] = useState(new Set<string>())
  const anchor = useRef<string | null>(null)
  const [previous, setPrevious] = useState(context)
  if (previous !== context) {
    anchor.current = null
    setPrevious(context)
    setSelected(new Set())
  }
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState<{
    work: InboxWork
    cooldown: boolean
    condition: string
  } | null>(null)
  const cooling = useStore(
    model.store,
    (s) => s.now < s.retryAt || (s.rateLimited && s.stale),
  )
  const lock = useRef(false)
  async function submit(work: InboxWork) {
    if (lock.current) return
    lock.current = true
    setFailure(null)
    setBusy(true)
    try {
      await applyInboxWork(model, work)
      setSelected(new Set())
    } catch (error) {
      setFailure({
        work,
        cooldown: model.store.getState().rateLimited,
        condition: mailCondition(error),
      })
    } finally {
      lock.current = false
      setBusy(false)
    }
  }
  return {
    editing,
    selected,
    busy,
    blocked: busy || cooling,
    failure: failure?.cooldown && cooling ? null : failure,
    toggleEdit: () => {
      setEditing(!editing)
      setSelected(new Set())
      anchor.current = null
    },
    selectAll: (rows: MailItem[], force = false) => {
      anchor.current = null
      setSelected(
        new Set(
          !force && rows.every((r) => selected.has(mailKey(r)))
            ? []
            : rows.map(mailKey),
        ),
      )
    },
    toggle: (row: MailItem, shown: MailItem[], shift: boolean) => {
      const key = mailKey(row)
      setSelected(
        toggleReportSelection(
          selected,
          shown.map(mailKey),
          key,
          !selected.has(key),
          shift ? anchor.current : null,
        ),
      )
      anchor.current = key
    },
    run: (rows: MailItem[], action: InboxWork['action']) =>
      void submit(inboxWork(rows, action)),
    retry: () => {
      if (failure) void submit(failure.work)
    },
  }
}
