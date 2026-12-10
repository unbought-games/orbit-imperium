import type { manufacturingQueue } from '../client-model/manufacturing-queue'
import { manufacturingQueueCompletion } from '../client-model/manufacturing-queue'
import { label } from '../ui/format'
import { NumberValue } from '../ui/number-value'
import { VisuallyHidden } from '../ui/visually-hidden'
import { manufacturingSummary } from './manufacturing-summary-model'
import { WorkQueue } from './work-queue'
import {
  ActiveWorkCard,
  WorkTimer as Timer,
  WorkTimers,
} from './active-work-card'

export function ManufacturingSummary({
  queue,
  now,
  countdown,
}: {
  queue: ReturnType<typeof manufacturingQueue>
  now: number
  countdown: (deadline: number) => string
}) {
  const { current, upcoming, percent } = manufacturingSummary(queue, now)
  const completion = manufacturingQueueCompletion(queue)
  const time = (due: number | undefined) =>
    due === undefined
      ? 'Awaiting confirmation'
      : countdown(due).replace(' remaining', '')
  if (!current) return null
  const producing = current.status === 'Producing'
  const waiting = producing && time(current.due) === 'Awaiting confirmation'
  const orders = upcoming.map((batch) => ({
    key: batch.id,
    item: batch.item,
    label: `${label(batch.item.id)} · ${batch.remaining} remaining`,
    badge: (
      <>
        ×<NumberValue value={batch.remaining} />
      </>
    ),
    pending: batch.due === undefined,
    details: (
      <>
        <span>{batch.status}</span>
        <dl>
          <Timer title="Starts in" value={time(batch.due)} />
          <Timer title="Order complete" value={time(batch.finalDue)} />
        </dl>
      </>
    ),
  }))
  return (
    <WorkQueue label="Manufacturing queue" orders={orders}>
      <ActiveWorkCard
        item={current.item}
        status={
          waiting
            ? 'Awaiting confirmation'
            : producing
              ? 'Building now'
              : current.status === 'Queued'
                ? 'Up next'
                : current.status
        }
        badge={
          <span title="Units remaining">
            <NumberValue value={current.remaining} />
            <VisuallyHidden> remaining</VisuallyHidden>
          </span>
        }
        percent={percent}
        progressLabel={`${label(current.item.id)} next unit estimated progress`}
        progressCycle={`${current.id}:${current.remaining}`}
        moving={producing && !waiting}
      >
        <WorkTimers>
          <Timer
            title={producing ? 'Next unit' : 'Starts in'}
            value={time(current.due)}
          />
          {upcoming.length > 0 && (
            <Timer title="This order" value={time(current.finalDue)} />
          )}
          <Timer
            title={upcoming.length > 0 ? 'Entire queue' : 'Until complete'}
            value={time(completion)}
            total
          />
        </WorkTimers>
      </ActiveWorkCard>
    </WorkQueue>
  )
}
