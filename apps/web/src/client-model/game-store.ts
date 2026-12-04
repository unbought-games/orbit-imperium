import { emptyTutorial, type TutorialRead } from './tutorial-engine'
import type { SocialMailbox } from './social-mailbox'
import type { components } from '../contracts'
import { createStore } from 'zustand/vanilla'
import type {
  AttemptLedger,
  Binding,
  BoundSettings,
  BoundView,
} from './commands'
import type { ReportHeaders, ReportDetail } from './report-state'
import type { ReportLoad } from './report-engine'
import type { ReportInbox } from './report-inbox'
import type { SubmittedIntent } from './game-projection'

export type GameState = {
  chatUpdates: number
  chatReconnects: number
  tutorial: TutorialRead
  binding: Binding | null
  view: BoundView | null
  settings: BoundSettings | null
  reportShares?: Record<
    string,
    Omit<components['schemas']['ReportShareStatus'], 'header'>
  >
  reportQueries: Map<
    string,
    { inbox: ReportInbox | null; load: ReportLoad | null }
  >
  reportInbox: ReportInbox | null
  reportInboxLoad: ReportLoad | null
  reportDetails: Map<string, ReportDetail>
  reportDetailLoads: Map<string, ReportLoad>
  recoveredMutations: { social: number; alliance: number }
  archivedMailbox: SocialMailbox | null
  mailbox: SocialMailbox | null
  reportHeaders: ReportHeaders
  attempts: AttemptLedger
  hiddenOrderNotices: ReadonlySet<string>
  intents: Map<string, SubmittedIntent>
  receivedAt: number
  now: number
  message: string
  messageDetails: string | null
  stale: boolean
  ready: boolean
  accessLost: boolean
  retryAt: number
  rateLimited: boolean
  connectionInterrupted: boolean
  deliveryResumedAt: number | null
  foreground: boolean
  online: boolean
  incompatibleSchema: string | null
}

// One store per session/coordinator; never share account state across sessions.
export function createGameStore() {
  return createStore<GameState>()(() => ({
    chatUpdates: 0,
    chatReconnects: 0,
    tutorial: emptyTutorial(),
    binding: null,
    view: null,
    settings: null,
    reportQueries: new Map(),
    reportInbox: null,
    reportInboxLoad: null,
    reportDetails: new Map(),
    reportDetailLoads: new Map(),
    recoveredMutations: { social: 0, alliance: 0 },
    archivedMailbox: null,
    mailbox: null,
    reportHeaders: new Map(),
    attempts: new Map(),
    hiddenOrderNotices: new Set(),
    intents: new Map(),
    receivedAt: 0,
    now: 0,
    message: '',
    messageDetails: null,
    stale: false,
    ready: false,
    accessLost: false,
    retryAt: 0,
    rateLimited: false,
    connectionInterrupted: false,
    deliveryResumedAt: null,
    foreground: true,
    online: true,
    incompatibleSchema: null,
  }))
}
