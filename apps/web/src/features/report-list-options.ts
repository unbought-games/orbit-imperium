import type { ReportFilter, ReportSort } from './report-triage'

export const reportSortOptions = [
  { value: 'newest', label: 'Newest first', short: 'Newest' },
  { value: 'oldest', label: 'Oldest first', short: 'Oldest' },
  { value: 'total', label: 'Most resources', short: 'Resources' },
  { value: 'fleet', label: 'Fleet score', short: 'Fleet' },
  { value: 'defenses', label: 'Defense score', short: 'Defense' },
] as const satisfies readonly {
  value: ReportSort
  label: string
  short: string
}[]

export type ReportListOptions = {
  sort: (typeof reportSortOptions)[number]['value']
  status: Exclude<ReportFilter, 'espionage'>
  kind: string
}
export const defaultReportOptions: ReportListOptions = {
  sort: 'newest',
  status: 'all',
  kind: 'all',
}
export const reportTypes = [
  'Phalanx',
  'DevelopmentQueueCleared',
  'Combat',
  'SiteEncounter',
  'Espionage',
  'Returned',
  'Delivered',
  'Harvested',
  'Deployed',
  'Recalled',
  'SpyContact',
  'ContactLost',
  'MissionFailed',
  'Colonized',
  'ColonizationFailed',
  'MissileImpact',
  'PlanetAbandoned',
  'MoonCreated',
  'MoonDestroyed',
  'MoonFleetRedirected',
  'MoonTargetLost',
] as const
