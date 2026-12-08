import type { GameState } from '../../client-model/game-store'
import { attemptKey } from '../../client-model/commands'
import {
  activeAttempt,
  developmentQueuePosition,
} from '../../client-model/game-projection'
import { buildingProgress } from '../../client-model/building-progress'
import {
  latestProgressionAttempt,
  type ActionTarget,
} from './action-feedback-model'
import { actionMessage } from '../../ui/action-announcements'

/** Local interaction identity and animation start; game results stay in the store. */
export type BuildGesture = { key: string; at: number }
export const BUILD_ACKNOWLEDGMENT_MS = 3000

export function quickBuildFeedback(
  state: GameState,
  target: ActionTarget,
  gesture: BuildGesture | null,
  canQueue = false,
) {
  const latest = latestProgressionAttempt(state.attempts, target)
  const submitted = gesture ? state.attempts.get(gesture.key) : undefined
  const progress = buildingProgress(state, target.body)
  const work = progress?.building === target.item.id ? progress : null
  const problem = latest?.status === 'rejected' ? actionMessage(latest) : ''
  const uncertain = latest?.status === 'uncertain'
  const unresolved = !!latest && activeAttempt(latest, state.view)
  const intent =
    latest &&
    state.intents.get(
      attemptKey(latest.envelope.binding, latest.envelope.command_id),
    )
  const queued = !!developmentQueuePosition(intent?.quote)
  const acknowledging = !!(
    gesture &&
    submitted &&
    submitted === latest &&
    submitted.status !== 'rejected' &&
    submitted.status !== 'uncertain' &&
    state.now - gesture.at < BUILD_ACKNOWLEDGMENT_MS
  )
  let phase: 'hammer' | 'uncertain' | 'check' | 'pending' | 'countdown' =
    'hammer'
  let status =
    work?.secondsRemaining === null
      ? 'Checking completion'
      : (work?.status ?? '')
  if (uncertain) {
    phase = 'uncertain'
    status = 'Build confirmation delayed. Check status.'
  } else if (acknowledging) {
    phase = 'check'
    if (queued) {
      status =
        submitted?.status === 'committed'
          ? 'Construction queued'
          : 'Confirming queued order'
    } else {
      status =
        work?.status === 'In progress'
          ? 'Construction started'
          : 'Build requested; confirming'
    }
  } else if (
    unresolved &&
    work?.status !== 'Cancelling' &&
    (queued || !intent?.quote)
  ) {
    phase = 'pending'
    // Restored envelopes can lack their quote, so the active job may be an
    // earlier level rather than evidence that this attempt started.
    status = queued ? 'Confirming queued order' : 'Checking order status'
  } else if (work?.status === 'In progress' && work.secondsRemaining !== null) {
    if (unresolved || !canQueue) phase = 'countdown'
  } else if (unresolved || work) {
    phase = 'pending'
  }
  return {
    phase,
    problem,
    work,
    recoveryId: uncertain ? latest.envelope.command_id : null,
    status,
  }
}
