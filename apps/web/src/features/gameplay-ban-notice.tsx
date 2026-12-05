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

export function GameplayBanNotice({
  until,
  universeName,
  onVacation,
}: {
  until: number
  universeName: string
  onVacation: boolean
}) {
  return (
    <Section aria-label="Gameplay ban" className={styles.banNotice}>
      <div role="status">
        <p>
          <strong>Gameplay ban in {universeName}</strong>
          {' · '}Ends <BanDeadline at={until} />
        </p>
        <p>
          You can browse the galaxy and manage your reports.
          {onVacation && ' Vacation mode stays on after the ban ends.'}
        </p>
      </div>
    </Section>
  )
}
