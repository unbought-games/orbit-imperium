import { useStore } from 'zustand'
import { can, type AllianceDetail } from '../../client-model/alliances'
import { currentServerTime } from '../../client-model/game-projection'
import { useGameScreen } from '../../shell/screen-context'
import { routeTarget } from '../../shell/route-target'
import { Link } from '../../ui/link'
import { DeclareWar, WarActions } from './war-actions'
import { WarList } from './war-list'
import {
  warOpponent,
  warPhase,
  type AllianceWar,
  type WarParty,
} from './war-model'
import type { Run } from './shared'
import styles from './wars.module.css'

export function WarPartyLink({
  party,
  ownAlliance,
}: {
  party: WarParty
  ownAlliance?: string
}) {
  const { universeName, body } = useGameScreen()
  const mine = party.id === ownAlliance
  return (
    <Link
      {...routeTarget(
        universeName,
        mine ? 'alliance' : 'alliance-discover',
        body?.id,
      )}
      search={mine ? {} : { alliance: party.id }}
    >
      {party.name} [{party.tag}]
    </Link>
  )
}

export function Diplomacy({
  subject,
  wars,
  own,
  busy,
  run,
}: {
  subject: WarParty
  wars: readonly AllianceWar[]
  own?: AllianceDetail | null
  busy: boolean
  run: Run
}) {
  const { model } = useGameScreen()
  const now = useStore(model.store, currentServerTime)
  const self = own?.summary.id
  const foreign = subject.id !== self
  const manage = !!own && can(own, 'ManageWars')
  const current = wars.filter((war) => warPhase(war, now) !== 'ended')
  const canDeclare =
    foreign &&
    manage &&
    !current.some((war) => warOpponent(war, subject.id).id === self)
  if (!foreign && !current.length) return null
  return (
    <section className={styles.section} aria-label="Alliance wars">
      <h3>Alliance wars</h3>
      <WarList
        wars={current}
        now={now}
        alliance={subject.id}
        empty="No current wars or truces."
        partyLink={(party) => <WarPartyLink party={party} ownAlliance={self} />}
        actions={(war) =>
          self &&
          manage &&
          (war.declarer.id === self || war.opponent.id === self) &&
          now < war.ends_at ? (
            <WarActions war={war} alliance={self} run={run} busy={busy} />
          ) : null
        }
      />
      {canDeclare && self && (
        <div>
          <DeclareWar
            alliance={self}
            opponent={subject}
            busy={busy}
            run={run}
          />
        </div>
      )}
    </section>
  )
}
