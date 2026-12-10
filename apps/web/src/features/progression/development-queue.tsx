import type { components } from '../../contracts'
import type { Coordinator } from '../../client-model/coordinator'
import { pendingCommand } from '../../client-model/game-projection'
import { ConfirmationButton } from '../../ui/confirmation-button'
import { bodyName, coordinates, label } from '../../ui/format'
import type { BoundView, Command } from '../../client-model/commands'
import type { UpcomingOrder } from '../work-queue'
import styles from './detail-layout.module.css'

type Schemas = components['schemas']
type LevelOperation = Schemas['Construction3'] | Schemas['ResearchOperationDto']

export function upcomingLevelOrders(
  work: LevelOperation | null | undefined,
  view: BoundView,
  model?: Coordinator,
): UpcomingOrder[] {
  if (!work?.waiting?.length || view.protocol === 2) return []
  const waiting = work.waiting
  const depth = view.progression.limits.development_queue_depth
  return waiting.map((entry, index) => {
    const item: Schemas['CatalogKey3'] =
      'research' in entry
        ? { kind: 'Research', id: entry.research }
        : { kind: 'Building', id: entry.building }
    const host =
      'host' in entry
        ? view.bodies.find((body) => body.id === entry.host)
        : null
    const name = label(item.id)
    const level = entry.target_level
    const demolition = 'action' in entry && entry.action === 'Demolition'
    const badge = demolition ? `↓ ${level}` : `Lvl ${level}`
    const title = `${name} · ${demolition ? 'Demolish to level' : 'Level'} ${level}`
    const removed = waiting.length - index
    const command: Command | null =
      work.queue_revision == null
        ? null
        : {
            type: 'TrimDevelopmentQueue',
            operation: work.id,
            expected_revision: work.queue_revision,
            keep_waiting: index,
          }
    return {
      key: `${work.id}:${index}:${item.id}:${level}`,
      item,
      label: title,
      badge,
      details: (
        <>
          <span>
            Position {index + 2}
            {depth && depth >= index + 2 ? ` of ${depth}` : ''}
          </span>
          {'host' in entry && (
            <p>
              {host
                ? `Host ${bodyName(host)} ${coordinates(host)}`
                : 'Former colony'}
            </p>
          )}
          <p>Resources are charged when this order starts.</p>
        </>
      ),
      action:
        command && model
          ? (focusPrevious) => (
              <ConfirmationButton
                key={work.queue_revision}
                variant="secondary"
                size="small"
                dialogTitle={
                  removed === 1
                    ? 'Remove this order?'
                    : `Remove ${removed} orders?`
                }
                confirmLabel={
                  removed === 1 ? 'Remove order' : `Remove ${removed} orders`
                }
                cancelLabel="Keep orders"
                review={
                  <p>
                    {removed === 1
                      ? `${title} will be removed from the queue.`
                      : `${title} and every order after it will be removed. Earlier orders will continue.`}
                  </p>
                }
                disabled={pendingCommand(model.store.getState(), command)}
                onConfirm={() => {
                  focusPrevious()
                  void model.send(command)
                }}
              >
                Remove from queue
              </ConfirmationButton>
            )
          : undefined,
    }
  })
}

export function QueueTerms({ position }: { position: number }) {
  return (
    <p className={styles.note}>
      Queue position {position}. Resources are charged when this order starts.
      If it cannot start, this order and all later orders are cleared.
    </p>
  )
}
