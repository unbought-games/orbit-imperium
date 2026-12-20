import { CommunityRewardsProvider } from './community-rewards-context'
import { PlayerPreferencesProvider } from './player-preferences-context'
import { InsigniaProvider } from './insignia-context'
import { ShipAppearancesProvider } from './ship-appearances-context'
import { ShipCustomizationLaunchProvider } from './ship-customization-launch-provider'
import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  type ReactNode,
} from 'react'
import { useStore } from 'zustand'
import {
  PlayerProfilesController,
  currentPlayer,
} from '../client-model/player-profiles'
import {
  playerProfilesApi,
  type ProfileSource,
} from '../adapters/player-profiles'
import { useGameSession } from './session-context'
import { playerProfileCache } from '../adapters/player-profile-cache'

export const PlayerProfilesContext =
  createContext<PlayerProfilesController | null>(null)
export function PlayerProfilesProvider({
  csrf,
  children,
}: {
  csrf: string
  children: ReactNode
}) {
  const { view } = useGameSession()
  const { account, player, universe, epoch } = view.binding
  // Refresh credential-bound clients without remounting an open reader draft.
  // SessionContext still resets the subtree on an actual binding change.
  const controller = useMemo(() => {
    const binding = { account, player, universe, epoch }
    return new PlayerProfilesController(
      playerProfilesApi(binding, csrf),
      playerProfileCache(binding),
    )
  }, [account, player, universe, epoch, csrf])
  useEffect(() => {
    const stop = controller.start()
    const release = controller.watch({ type: 'SelfAccount' })
    return () => {
      release()
      stop()
    }
  }, [controller])
  return (
    <PlayerProfilesContext.Provider value={controller}>
      <InsigniaProvider
        binding={view.binding}
        csrf={csrf}
        changed={controller.refreshAll}
      >
        <CommunityRewardsProvider csrf={csrf} changed={controller.refreshAll}>
          <PlayerPreferencesProvider binding={view.binding} csrf={csrf}>
            <ShipAppearancesProvider binding={view.binding} csrf={csrf}>
              <ShipCustomizationLaunchProvider>
                {children}
              </ShipCustomizationLaunchProvider>
            </ShipAppearancesProvider>
          </PlayerPreferencesProvider>
        </CommunityRewardsProvider>
      </InsigniaProvider>
    </PlayerProfilesContext.Provider>
  )
}
function useController() {
  const controller = useContext(PlayerProfilesContext)
  if (!controller) throw new Error('Player profiles require a game session.')
  return controller
}
export function useProfileSource(
  source: ProfileSource | null,
  revision?: string,
) {
  const controller = useController()
  const key = source ? JSON.stringify(source) : null
  useEffect(() => {
    if (key) return controller.watch(JSON.parse(key) as ProfileSource)
  }, [controller, key, revision])
}
/** Observe current public identity for known player IDs without duplicating it in a screen. */
export function useProfilePlayers(players: readonly string[]) {
  const controller = useController()
  const key = JSON.stringify([...new Set(players)].sort())
  useEffect(() => {
    const ids = JSON.parse(key) as string[]
    const releases: (() => void)[] = []
    for (let offset = 0; offset < ids.length; offset += 50)
      releases.push(
        controller.watch({
          type: 'Rankings',
          players: ids.slice(offset, offset + 50),
        }),
      )
    return () => releases.forEach((release) => release())
  }, [controller, key])
}

export function useRefreshPlayerProfiles() {
  return useController().refreshAll
}

export function usePlayerDisplay(player: string) {
  const controller = useContext(PlayerProfilesContext)
  return useStore(controller?.store ?? emptyProfiles, (state) =>
    currentPlayer(state, player),
  )
}

/** Retain authored identity when a short-lived supporter observation expires. */
export function usePlayerIdentity(player: string) {
  const controller = useContext(PlayerProfilesContext)
  return useStore(
    controller?.store ?? emptyProfiles,
    (state) => state.players[player],
  )
}

/** Authoritative profile observations for pure compact-label projections. */
export function usePlayerDisplays() {
  const controller = useContext(PlayerProfilesContext)
  return useStore(controller?.store ?? emptyProfiles, (state) => state.players)
}

// Standalone report renderers can show known names without an authenticated
// profile provider; this immutable empty store never carries account data.
const emptyProfiles = new PlayerProfilesController(async () => {
  throw new Error('No profile session')
}).store
