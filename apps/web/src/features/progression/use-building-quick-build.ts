import { useState } from 'react'
import { useStore } from 'zustand'
import { quickBuildFeedback, type BuildGesture } from './quick-build-feedback'
import { buildingProgress } from '../../client-model/building-progress'
import { pending } from './shared'
import type { ProgressionProps } from './shared'
import { progressionCommand, type ProgressionRequest } from './options'
import { useProgressionOptions } from './use-progression-options'

export function useBuildingQuickBuild({
  model,
  view,
  request,
  unavailable,
}: {
  model: ProgressionProps['coordinator']
  view: ProgressionProps['view']
  request: Extract<ProgressionRequest, { type: 'Upgrade' }>
  unavailable: string
}) {
  const state = useStore(model.store)
  const [gesture, setGesture] = useState<BuildGesture | null>(null)
  const work = buildingProgress(state, request.body)
  // Cost-only queries remain reusable while work is active. Command eligibility
  // must be inspected again after confirmed completion or cancellation.
  const queueEnabled =
    (view.progression.limits.development_queue_depth ?? 1) > 1
  const blockedByWork = work && !queueEnabled
  const inspection = useProgressionOptions(
    model,
    view,
    unavailable || blockedByWork ? null : request,
  )
  const command = progressionCommand(inspection.proposal)
  const reason = unavailable
    ? unavailable
    : blockedByWork
      ? 'Construction already in progress'
      : inspection.loading
        ? 'Loading build details…'
        : inspection.error
          ? inspection.error
          : command && pending(model, command)
            ? 'Waiting for a pending command'
            : inspection.proposal?.blockers.length
              ? inspection.proposal.blockers.some(
                  (b) => b.code === 'QueueCapacity',
                )
                ? 'Construction queue full'
                : 'Build requirements not met'
              : !command
                ? 'Construction is unavailable'
                : ''
  const feedback = quickBuildFeedback(
    state,
    {
      body: request.body,
      item: { kind: 'Building', id: request.building },
    },
    gesture,
    !reason && !!inspection.proposal?.queue_position,
  )
  return {
    ...inspection,
    reason,
    feedback,
    recover: () => {
      if (feedback.recoveryId) void model.recover(feedback.recoveryId)
    },
    submit: () => {
      if (
        !reason &&
        feedback.phase === 'hammer' &&
        command &&
        inspection.proposal
      ) {
        void model.send(command, inspection.proposal, (key) => {
          setGesture({
            key,
            at: model.store.getState().now,
            queued: !!inspection.proposal?.queue_position,
          })
        })
      }
    },
  }
}
