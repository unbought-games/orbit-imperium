import type { Briefing } from './actions'
import type { FleetSummaryRow } from '../command-hud/fleet-summary'

/** Each angle has one shared credit. A flight is not a credit until it returns. */
export function surveyChart(
  { first_angle, fixes }: Pick<Briefing, 'first_angle' | 'fixes'>,
  fleets: Pick<FleetSummaryRow, 'target' | 'mission' | 'leg'>[],
) {
  const angles = [1, 2, 3, 4].map((angle) => {
    const fix = fixes.find((f) => f.angle === angle)
    const flight = fleets.find(({ target, mission }) => {
      const at = target.coordinates
      return (
        mission === 'Espionage' &&
        at?.galaxy === 1 &&
        at.system === 101 &&
        at.position === angle
      )
    })
    return {
      angle,
      fix,
      open: angle === first_angle || angle === first_angle + 1,
      flight: flight?.leg,
    }
  })
  const missing = angles.filter((a) => !a.fix)
  const current = missing.filter((a) => a.open)
  return {
    angles,
    current,
    ready: current.filter((a) => !a.flight),
    next: missing.filter((a) => !a.open),
    recorded: angles.length - missing.length,
    inFlight: angles.filter((a) => a.flight),
  }
}
