import type { components } from '../contracts'
type Header = components['schemas']['ReportHeader4']
export type ReportSort =
  | 'newest'
  | 'oldest'
  | 'metal'
  | 'crystal'
  | 'deuterium'
  | 'total'
  | 'fleet'
  | 'defenses'
export type ReportFolder = 'inbox' | 'archived'
export type ReportFilter = 'all' | 'espionage' | 'starred' | 'unread'
export function reportMetric(report: Header, sort: ReportSort): bigint | null {
  if (sort === 'newest' || sort === 'oldest') return BigInt(report.observed_at)
  if (sort === 'fleet' || sort === 'defenses') {
    const value =
      sort === 'fleet' ? report.fleet_investment : report.defense_investment
    return value == null ? null : BigInt(value)
  }
  const preview = report.preview
  if (
    preview?.kind !== 'Espionage' ||
    preview.resources?.visibility !== 'Known'
  )
    return null
  const resources = preview.resources.value
  return sort === 'total'
    ? Object.values(resources).reduce((sum, value) => sum + BigInt(value), 0n)
    : BigInt(resources[sort])
}
/** Unknown observations always follow known values, including a known zero. */
export function compareReportValues(
  a: bigint | null,
  b: bigint | null,
  lowFirst = false,
) {
  if (a === b) return 0
  if (a === null) return 1
  if (b === null) return -1
  return (a < b ? 1 : -1) * (lowFirst ? -1 : 1)
}
// Chronological pages already order simultaneous events and their results.
// Only the server knows which reports belong together. Stable sort retains it.
export function reportTie(a: Header, b: Header, sort: ReportSort) {
  return sort === 'newest' || sort === 'oldest' ? 0 : b.id.localeCompare(a.id)
}
export function triageReports(
  reports: Header[],
  sort: ReportSort,
  ascending: boolean,
  filter: ReportFilter,
  knownOnly: boolean,
  folder: ReportFolder = 'inbox',
  kind = 'all',
) {
  return reports
    .filter(
      (report) =>
        report.hidden === (folder === 'archived') &&
        (kind === 'all' || report.kind === kind) &&
        (filter !== 'espionage' || report.kind === 'Espionage') &&
        (filter !== 'starred' || report.starred) &&
        (filter !== 'unread' || !report.read) &&
        (!knownOnly || reportMetric(report, sort) !== null),
    )
    .sort((a, b) => {
      const av = reportMetric(a, sort),
        bv = reportMetric(b, sort)
      const order = compareReportValues(
        av,
        bv,
        sort === 'oldest' || (sort !== 'newest' && ascending),
      )
      return order || b.observed_at - a.observed_at || reportTie(a, b, sort)
    })
}
export function ageCutoff(hours: string, now: number): number | null {
  if (!/^\d+(\.\d+)?$/.test(hours.trim())) return null
  const duration = Number(hours) * 3_600_000
  const cutoff = now - duration
  return duration > 0 && Number.isSafeInteger(Math.floor(cutoff))
    ? cutoff
    : null
}
export function olderUnstarred(
  reports: Header[],
  hours: string,
  now: number,
): Header[] {
  const cutoff = ageCutoff(hours, now)
  return cutoff === null
    ? []
    : reports.filter((r) => !r.starred && !r.hidden && r.observed_at < cutoff)
}
