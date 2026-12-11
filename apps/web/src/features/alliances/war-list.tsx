import type { ReactNode } from 'react'
import { Timestamp } from '../../ui/timestamp'
import {
  warEndLabel,
  warOpponent,
  warPhase,
  type AllianceWar,
  type WarParty,
} from './war-model'
import styles from './wars.module.css'

export function WarList({
  wars,
  now,
  alliance,
  partyLink,
  actions,
  empty,
}: {
  wars: readonly AllianceWar[]
  now: number
  alliance?: string
  partyLink: (party: WarParty) => ReactNode
  actions?: (war: AllianceWar) => ReactNode
  empty?: string
}) {
  const visible = wars.filter((war) => {
    const phase = warPhase(war, now)
    return phase !== 'ended' && (alliance || phase !== 'truce')
  })
  if (!visible.length)
    return empty ? <p className={styles.muted}>{empty}</p> : null
  return (
    <ul className={styles.list}>
      {visible.map((war) => {
        const phase = warPhase(war, now)
        const peer = alliance && warOpponent(war, alliance)
        const offer =
          war.peace_offered_by === war.declarer.id ? war.declarer : war.opponent
        return (
          <li key={war.id}>
            <div className={styles.row}>
              <div>
                <span className={styles.parties}>
                  {peer ? (
                    war.end_reason === 'disbanded' &&
                    war.ended_by === peer.id ? (
                      `${peer.name} [${peer.tag}]`
                    ) : (
                      partyLink(peer)
                    )
                  ) : (
                    <>
                      {partyLink(war.declarer)}{' '}
                      <span className={styles.muted}>vs.</span>{' '}
                      {partyLink(war.opponent)}
                    </>
                  )}
                </span>
                <p className={styles.timing}>
                  {phase === 'truce' ? (
                    <>
                      {warEndLabel(war)}. Truce until{' '}
                      <Timestamp value={war.truce_until} defaultView="local" />.
                    </>
                  ) : phase === 'notice' ? (
                    <>
                      War starts{' '}
                      <Timestamp value={war.starts_at} defaultView="local" />{' '}
                      and ends{' '}
                      <Timestamp value={war.ends_at} defaultView="local" />.
                    </>
                  ) : (
                    <>
                      War ends{' '}
                      <Timestamp value={war.ends_at} defaultView="local" />.
                    </>
                  )}
                </p>
                {phase !== 'truce' && war.peace_offered_by && (
                  <p className={styles.offer}>{offer.name} offered peace.</p>
                )}
              </div>
              <span className={styles.phase} data-phase={phase}>
                {phase === 'notice'
                  ? 'Declared'
                  : phase === 'active'
                    ? 'At war'
                    : 'Truce'}
              </span>
            </div>
            {actions?.(war)}
          </li>
        )
      })}
    </ul>
  )
}
