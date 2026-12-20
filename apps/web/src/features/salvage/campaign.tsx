import { Orbit, Shield, Swords } from 'lucide-react'
import { Timestamp } from '../../ui/timestamp'
import { cutoff } from '../keel/model'
import type { Briefing } from './actions'
import styles from './briefing.module.css'

export function Campaign({ data }: { data: Briefing }) {
  const yard = data.keel
  if (!yard) return null
  const sons = yard.sons ?? data.recruitment?.membership === 'sons'
  const outcome = yard.ark?.crossed
  const Side = sons ? Swords : Shield
  return (
    <header className={styles.campaign} data-sons={sons}>
      <div className={styles.kicker}>
        <Orbit size={16} aria-hidden />
        Andromeda · Mission log
      </div>
      <h1>
        {outcome === undefined
          ? 'The last crossing'
          : outcome
            ? 'The ark made it through'
            : 'The ark was lost'}
      </h1>
      <p>
        {outcome === undefined
          ? 'The ark has one shot at the wormhole in System 101. If it holds together, the survivors escape Andromeda. If it breaks apart, they’re lost.'
          : outcome
            ? 'The survivors reached the other side of the wormhole.'
            : 'The crossing failed. The survivors never reached the other side.'}
      </p>
      <div className={styles.allegiance}>
        <Side size={16} aria-hidden />
        <strong>
          {sons
            ? 'Sons of the Last Sun'
            : data.recruitment?.membership === 'other'
              ? 'Allied captain · Outside the Sons'
              : 'Independent captain'}
        </strong>
        {outcome === undefined && (
          <span>
            {sons
              ? 'Stop the ark. Raid the dock before each shift.'
              : 'Supply the ark or guard it from the Sons.'}
          </span>
        )}
      </div>
      <div className={styles.launch}>
        {outcome === undefined ? 'Launch' : 'Launched'}{' '}
        <Timestamp
          value={cutoff + 5 * 3600000}
          variant="chip"
          defaultView={outcome === undefined ? 'countdown' : 'local'}
        />
      </div>
    </header>
  )
}
