import type { Briefing } from '../salvage/actions'

export type MobilizationData = NonNullable<Briefing['mobilization']>
export type Yard = MobilizationData['yards'][number]
export type Stock = Yard['aid']
export const hasStock = (s: Stock) => Object.values(s).some((n) => n > 0)
export const itemName = (item: string) =>
  item.replace(/([a-z])([A-Z])/g, '$1 $2')
export const orderPage = (item: string) =>
  ['Shipyard', 'RoboticsFactory'].includes(item) ? 'facilities' : 'shipyard'

export function clock(ms: number) {
  return (
    new Date(ms).toLocaleString('en-US', {
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
      second: '2-digit',
      hourCycle: 'h23',
      timeZone: 'UTC',
    }) + ' UTC'
  )
}

export function duration(ms: number) {
  const seconds = Math.floor(ms / 1000)
  return (
    [
      Math.floor(seconds / 3600) + 'h',
      Math.floor((seconds % 3600) / 60) + 'm',
      (seconds % 60) + 's',
    ]
      .filter((x) => !x.startsWith('0'))
      .join(' ') || '0s'
  )
}

export function restriction(m: MobilizationData, y: Yard) {
  if (m.closed) return 'The yards have closed for launch.'
  if (m.stopped)
    return 'Civilian crews are standing by. Check back when work resumes.'
  if (m.restricted) return 'Resume gameplay before calling the crew.'
  if (y.until)
    return (
      'Paid work runs until ' +
      clock(y.until) +
      '. Return when both queues clear or choose another planet.'
    )
  if (!y.fields) return 'No free field. Free one here or choose another planet.'
  if (!y.ready) return 'The factory is unavailable here. Check Facilities.'
}
