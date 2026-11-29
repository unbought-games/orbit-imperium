import {
  createContext,
  useContext,
  useEffect,
  useState,
  useRef,
  type RefObject,
  type ReactNode,
} from 'react'
import { useStore } from 'zustand'
import type { Coordinator } from '../../client-model/coordinator'
import { SocialController } from '../../client-model/social'
import { useMessageDrafts } from './use-message-drafts'

import {
  defaultReportOptions,
  type ReportListOptions,
} from '../report-list-options'

type MailSession = {
  reportOptions: ReportListOptions
  setReportOptions: (options: ReportListOptions) => void
  searchCaret: RefObject<number | null>
  controller: SocialController
  drafts: ReturnType<typeof useMessageDrafts>
  inboxSearch: string
  setInboxSearch: (value: string) => void
  inboxFilter: 'all' | 'unread'
  setInboxFilter: (value: 'all' | 'unread') => void
  inboxLimit: number
  setInboxLimit: (value: number) => void
}
const Session = createContext<MailSession | null>(null)
/** Keep drafts and uncertain commands together as the player switches folders. */
export function SocialSession({
  model,
  children,
}: {
  model: Coordinator
  children: ReactNode
}) {
  const [controller] = useState(
    () =>
      new SocialController({
        read: (q) => model.socialQuery(q),
        command: (q) => model.socialCommand(q),
        readAlliance: async () =>
          (await model.allianceQuery({ type: 'Mine' }))?.alliance ?? null,
        newId: model.newCommandId,
      }),
  )
  const [reportOptions, setReportOptions] = useState(defaultReportOptions)
  const searchCaret = useRef<number | null>(null)
  const [inboxSearch, setInboxSearch] = useState('')
  const [inboxFilter, setInboxFilter] = useState<'all' | 'unread'>('all')
  const [inboxLimit, setInboxLimit] = useState(50)
  const drafts = useMessageDrafts(
    useStore(controller.store, (s) => s.completed),
  )
  useEffect(() => () => controller.clear(), [controller])
  return (
    <Session.Provider
      value={{
        controller,
        reportOptions,
        setReportOptions,
        searchCaret,
        drafts,
        inboxSearch,
        setInboxSearch,
        inboxFilter,
        setInboxFilter,
        inboxLimit,
        setInboxLimit,
      }}
    >
      {children}
    </Session.Provider>
  )
}
export function useMailSession() {
  const session = useContext(Session)
  if (!session) throw Error('Messages requires a social session')
  return session
}
