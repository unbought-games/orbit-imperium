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

export function GameplayBanNotice({ until }: { until: number }) {
  return (
    <Section aria-label="Gameplay ban" className={styles.banNotice}>
      <p role="status">
        You’ve been banned until <BanDeadline at={until} />.
      </p>
    </Section>
  )
}
