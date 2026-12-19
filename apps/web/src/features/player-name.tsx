import { WarMark } from './war-mark'
import { EmpireInsignia } from './empire-insignia'
import { PlayerProfile } from './player-profile'
import { createContext, useContext, type Ref } from 'react'
import { usePlayerDisplay } from '../shell/player-profiles-context'
import { identityTextParts } from './identity-text'
import { SupporterIdentity } from './supporter-identity'
import { playerLabel, type PlayerNames } from './player-label'
import styles from './player-name.module.css'
import {
  AllianceTag,
  HistoricalAlliances,
  type AllianceIdentity,
} from './player-alliance'

export const PlayerBotLabels = createContext(true)
export const PlayerKinds = createContext<Record<string, 'human' | 'bot'>>({})

/** Public identity with current affiliation, unless a report binds historical facts. */
export function PlayerName({
  player,
  fallback,
  names,
  alliance,
  linkAlliance = true,
  showWar = true,
  showInsignia = true,
  showBotLabel,
  interactive = true,
  openDossier = false,
  triggerRef,
  truncate = false,
}: {
  truncate?: boolean
  player: string
  fallback?: string
  names?: PlayerNames
  alliance?: AllianceIdentity | null
  linkAlliance?: boolean
  showWar?: boolean
  showInsignia?: boolean
  showBotLabel?: boolean
  triggerRef?: Ref<HTMLElement>
  interactive?: boolean
  openDossier?: boolean
}) {
  const defaultBotLabel = useContext(PlayerBotLabels)
  const profile = usePlayerDisplay(player)
  const kinds = useContext(PlayerKinds)
  const historical = useContext(HistoricalAlliances)
  const affiliation =
    historical !== undefined
      ? historical[player]
      : alliance !== undefined
        ? alliance
        : profile?.alliance
  const name = profile?.username ?? fallback ?? playerLabel(player, names)
  const bot = (profile?.kind ?? kinds[player]) === 'bot'
  const identity = (
    <span className={styles.identity}>
      <SupporterIdentity
        name={name}
        tier={profile?.supporter_tier}
        mark={
          showInsignia && profile?.insignia ? (
            <EmpireInsignia appearance={profile.insignia} size="inline" />
          ) : undefined
        }
      />
      {(showBotLabel ?? defaultBotLabel) && bot && (
        <>
          {' '}
          <span
            title="Automated player"
            aria-label="Bot"
            className={styles.bot}
          >
            Bot
          </span>
        </>
      )}
      {affiliation && (
        <>
          {' '}
          <AllianceTag
            alliance={affiliation}
            linked={!interactive && linkAlliance}
          />
        </>
      )}
    </span>
  )
  return (
    <>
      {interactive ? (
        <PlayerProfile
          openDossier={openDossier}
          triggerRef={triggerRef}
          truncate={truncate}
          player={player}
          name={name}
          profile={profile}
          alliance={affiliation}
          bot={bot}
          historical={historical !== undefined}
        >
          {identity}
        </PlayerProfile>
      ) : (
        identity
      )}
      {showWar && historical === undefined && profile?.war_with_viewer && (
        <>
          {' '}
          <WarMark war={profile.war_with_viewer} />
        </>
      )}
    </>
  )
}

/** Printed names stay as published, even when the linked empire changes
 * its name, affiliation or supporter status. Also works outside a session. */
export function PrintedPlayerName({
  player,
  name,
  insignia,
  className,
}: {
  player: string
  name: string
  insignia?: import('../adapters/insignias').InsigniaAppearance
  className: string
}) {
  const { first, middle, last } = identityTextParts(name)
  return (
    <a
      className={className}
      href={`/profiles/empire/${encodeURIComponent(player)}`}
    >
      {insignia ? (
        <span className={styles.printedName}>
          <span className={styles.initial}>
            <EmpireInsignia appearance={insignia} size="inline" />
            {first || last}
          </span>
          {middle}
          {first && last}
        </span>
      ) : (
        name
      )}
    </a>
  )
}
