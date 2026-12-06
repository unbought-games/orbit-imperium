import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import type { routeTarget } from '../shell/route-target'
import { Link } from '../ui/link'
import { useStore } from 'zustand'
import { activeGameplayBanUntil } from '../client-model/game-projection'
import { useGameSession } from '../shell/session-context'
import { Section } from '../ui/section'
import styles from './vacation.module.css'

const banDeadline = new Intl.DateTimeFormat(undefined, {
  year: 'numeric',
  month: 'short',
  day: 'numeric',
  hour: 'numeric',
  minute: '2-digit',
  second: '2-digit',
  timeZoneName: 'short',
})

export function BanDeadline({ at }: { at: number }) {
  return (
    <time dateTime={new Date(at).toISOString()}>{banDeadline.format(at)}</time>
  )
}

type SettingsLink = ReturnType<typeof routeTarget>

function BanReasonPreview({
  reason,
  settingsLink,
}: {
  reason: string
  settingsLink: SettingsLink
}) {
  const paragraph = useRef<HTMLParagraphElement>(null)
  const [clipped, setClipped] = useState(false)
  useLayoutEffect(() => {
    const element = paragraph.current
    if (!element) return
    const measure = () =>
      setClipped(element.scrollHeight > element.clientHeight)
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(element)
    return () => observer.disconnect()
  }, [reason])
  return (
    <>
      <p ref={paragraph} className={styles.reasonPreview}>
        Reason: {reason}
      </p>
      {clipped && <Link {...settingsLink}>Read full reason</Link>}
    </>
  )
}

export function GameplayBanNotice({
  children,
  settingsLink,
}: {
  children?: ReactNode
  settingsLink?: SettingsLink
}) {
  const { model, view } = useGameSession()
  const until = useStore(model.store, activeGameplayBanUntil)
  if (until === null || view.protocol !== 4) return children
  const reason = view.vacation?.gameplay_ban_reason
  return (
    <Section aria-label="Gameplay ban" className={styles.banNotice}>
      <div role="status">
        <p>
          You’ve been banned until <BanDeadline at={until} />.
        </p>
        {reason && (
          <div className={styles.banReason}>
            {settingsLink ? (
              <BanReasonPreview reason={reason} settingsLink={settingsLink} />
            ) : (
              <p>Reason: {reason}</p>
            )}
          </div>
        )}
      </div>
    </Section>
  )
}
