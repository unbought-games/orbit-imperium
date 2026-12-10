import { useRef, type ReactNode } from 'react'
import { ArrowRight, Radar } from 'lucide-react'
import type { components } from '../contracts'
import { resolveCatalogArt } from '../ui/artwork'
import { Popover } from '../ui/popover'
import { WorkCardSurface } from './active-work-card'
import styles from './work-queue.module.css'

export type UpcomingOrder = {
  key: string
  item: components['schemas']['CatalogKey3']
  label: string
  badge: ReactNode
  details: ReactNode
  pending?: boolean
  action?: (focusPrevious: () => void) => ReactNode
}

export function UpcomingOrders({
  orders,
  className,
}: {
  orders: UpcomingOrder[]
  className?: string
}) {
  const list = useRef<HTMLOListElement>(null)
  function focusPrevious(index: number) {
    // Trimming removes the open tile and everything after it. Keep keyboard
    // focus on the preceding order, or the active job when the tail is empty.
    const previous = list.current?.children[index - 1]?.querySelector('button')
    const active = list.current?.closest('section')?.querySelector('a')
    const target = previous ?? active
    target?.focus({ preventScroll: true })
  }
  if (!orders.length)
    return (
      <p className={styles.queueEmpty}>
        <Radar size={16} aria-hidden="true" />
        No further orders queued
      </p>
    )
  return (
    <div className={[styles.upcoming, className].filter(Boolean).join(' ')}>
      <div className={styles.queueHeading}>
        <span>
          <ArrowRight size={16} aria-hidden="true" /> Up next
        </span>
        <span>
          {orders.length} {orders.length === 1 ? 'order' : 'orders'}
        </span>
      </div>
      <ol ref={list} className={styles.orders} aria-label="Upcoming orders">
        {orders.map((order, index) => {
          const art = resolveCatalogArt(order.item)
          return (
            <li key={order.key}>
              <Popover
                label={order.label}
                positionerClassName={styles.queuePopover}
                activation={order.action ? 'press' : 'preview'}
                className={`${styles.order} ${order.pending ? styles.pending : ''}`}
                trigger={
                  <>
                    <img
                      src={art.thumbnail}
                      srcSet={art.srcSet}
                      sizes="48px"
                      width={48}
                      height={48}
                      alt=""
                    />
                    <span className={styles.quantity}>{order.badge}</span>
                    {index === 0 && (
                      <span className={styles.nextMark} aria-hidden="true" />
                    )}
                  </>
                }
              >
                <div className={styles.orderDetails}>
                  {order.details}
                  {order.action?.(() => focusPrevious(index))}
                </div>
              </Popover>
            </li>
          )
        })}
      </ol>
    </div>
  )
}

export function WorkQueue({
  label,
  orders,
  children,
}: {
  label: string
  orders: UpcomingOrder[]
  children: ReactNode
}) {
  return (
    <WorkCardSurface>
      <ol className={styles.queue} aria-label={label}>
        <li>{children}</li>
        {orders.length > 0 && (
          <li>
            <UpcomingOrders orders={orders} />
          </li>
        )}
      </ol>
      {orders.length === 0 && <UpcomingOrders orders={orders} />}
    </WorkCardSurface>
  )
}
