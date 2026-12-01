export type PlayerNames = Readonly<Record<string, string>>

export function playerLabel(player: unknown, names?: PlayerNames): string {
  if (typeof player !== 'string' || !player.trim()) return 'Unknown player'
  const name = names && Object.hasOwn(names, player) ? names[player] : undefined
  if (name?.trim()) return name.trim()
  const participant = /^participant-([1-9]\d*)$/.exec(player)
  return `Player ${participant?.[1] ?? player.slice(0, 8)}`
}
