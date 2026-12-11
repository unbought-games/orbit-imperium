/** Fragments received on the ship's command channel during the signal beat. */
export const orbHints = [
  'Galaxy 1 survey ends at 100. The echo keeps going.',
  'Last buoy, System 100. Picking up a second pulse beyond it.',
  'Galaxy 1 has a hundred entries. Why is the chart asking for another?',
  'Range check at 1:100. Something answered from farther out.',
  'Two red flashes past the last system. Checking the chart again.',
  'Navigation says end of chart. The forward control disagrees.',
  'Survey note from 1:100: the outbound channel is still open.',
  'Galaxy 1, outer edge. That return took one system too long.',
  'System 100 is behind the signal. Try the next bearing.',
  'Counting from Galaxy 1: ninety-nine, one hundred, one hun—',
] as const

const periodMs = 6 * 60_000
const durationMs = 15_000
const steps = [1, 3, 7, 9] as const

/** All devices on a player binding receive the same transmission window.
 * A late join can see its remainder; missed windows are never queued. */
export function orbHintWindow(serverNow: number, player: string) {
  const seed = Number.parseInt(player.slice(-8), 16)
  const elapsed = serverNow - (seed % periodMs)
  if (
    !Number.isFinite(elapsed) ||
    elapsed < 0 ||
    elapsed % periodMs >= durationMs
  )
    return null
  const slot = Math.floor(elapsed / periodMs)
  // Each stride is coprime to ten, so the rotation visits every line once.
  const index =
    ((slot % orbHints.length) * steps[seed % steps.length] + seed) %
    orbHints.length
  return { slot, text: orbHints[index] }
}
