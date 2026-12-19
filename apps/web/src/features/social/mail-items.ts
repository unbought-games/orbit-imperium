import { printedText } from '../newspaper/printed-text'
import { conversationSummary } from '../newspaper/correspondence'
import { compareReportValues, reportMetric, reportTie } from '../report-triage'
import type { ReportListOptions } from '../report-list-options'
import type { MailScope } from './mail-folders'
import type { SocialMailbox } from '../../client-model/social-mailbox'
import type { components } from '../../contracts'
import { orbReportGlance } from '../command-hud/report-glance'
import { reportKindLabel, reportListPreview } from '../report-preview'
import {
  MessagesSquare,
  Megaphone,
  UserRoundPlus,
  Newspaper,
} from 'lucide-react'

type Header = components['schemas']['ReportHeader4']
export function mailItems(
  mailbox: SocialMailbox | null,
  reports: Header[],
  viewer: string,
  names?: Record<string, string>,
  archived = false,
  sort: ReportListOptions['sort'] = 'newest',
) {
  const direct = (mailbox?.conversations ?? []).map(
    ({ contact, latest, unread }) => ({
      kind: 'conversation' as const,
      message: latest.id,
      id: contact.player,
      title: contact.username,
      label: 'Direct message',
      preview: (latest.sender === viewer ? 'You: ' : '') + latest.body,
      at: latest.sent_at,
      unread,
      icon: MessagesSquare,
      tone: 'direct',
      facts: [],
    }),
  )
  const circulars = (mailbox?.circulars ?? []).map((c) => ({
    kind: 'circular' as const,
    id: c.id,
    title: c.alliance_name,
    label: 'Alliance circular',
    preview: c.sender_name + ' · ' + c.body,
    at: c.sent_at,
    unread: !c.read,
    icon: Megaphone,
    tone: 'alliance',
    facts: [],
  }))
  const applications = (mailbox?.applicationNotices ?? []).map((notice) => ({
    kind: 'application' as const,
    id: notice.id,
    title: notice.username,
    label: 'Alliance application',
    preview: 'Applied to join your alliance',
    at: notice.created_at,
    unread: !notice.read,
    icon: UserRoundPlus,
    tone: 'alliance',
    facts: [],
  }))
  const newspaper = (mailbox?.pressNotices ?? []).map((notice) => ({
    kind: 'notice' as const,
    id: notice.id,
    byline: notice.type === 'Interview' ? notice.byline : undefined,
    ...(notice.type === 'Interview'
      ? conversationSummary(notice)
      : {
          title: printedText(notice.headline),
          label:
            notice.type === 'Edition'
              ? 'Newspaper edition'
              : 'Newspaper clipping',
          preview:
            notice.type === 'Edition'
              ? 'A new edition is in print.'
              : 'A clipping from the newsroom.',
          at: notice.created_at,
        }),
    unread: !notice.read,
    icon: Newspaper,
    tone: 'newspaper',
    facts: [],
  }))
  const observations = reportMailItems(
    reports.filter((r) => r.hidden === archived),
    viewer,
    names,
  )
  return [
    ...direct,
    ...circulars,
    ...applications,
    ...newspaper,
    ...observations,
  ].sort((a, b) => {
    const recent = b.at - a.at
    // Match the server cursor for reports observed in the same tick.
    const tie =
      a.kind === 'report' && b.kind === 'report'
        ? reportTie(a.header, b.header, sort)
        : a.kind.localeCompare(b.kind) || a.id.localeCompare(b.id)
    if (sort === 'newest') return recent || tie
    if (sort === 'oldest') return -recent || tie
    return (
      compareReportValues(
        a.kind === 'report' ? reportMetric(a.header, sort) : null,
        b.kind === 'report' ? reportMetric(b.header, sort) : null,
      ) ||
      recent ||
      tie
    )
  })
}
export function reportMailItems(
  reports: Header[],
  viewer: string,
  names?: Record<string, string>,
) {
  return reports.map((r) => {
    const glance = orbReportGlance(r, viewer)
    const { facts, strength } = reportListPreview(r)
    return {
      kind: 'report' as const,
      header: r,
      id: r.id,
      title: glance.title,
      label: reportKindLabel(r.kind),
      preview: [glance.player && names?.[glance.player], glance.location]
        .filter(Boolean)
        .join(' · '),
      at: r.observed_at,
      unread: !r.read,
      icon: glance.icon,
      tone: glance.tone,
      strength,
      facts:
        r.kind === 'Espionage'
          ? facts
          : facts.filter((f) => typeof f !== 'string').slice(0, 1),
    }
  })
}
export type MailItem = ReturnType<typeof mailItems>[number]
export function matchingMail(
  items: MailItem[],
  search: string,
  unread: boolean,
  scope: MailScope = 'Inbox',
) {
  const term = search.trim().toLocaleLowerCase()
  return items.filter(
    (item) =>
      (scope === 'Inbox' ||
        scope === 'Archived' ||
        scope === scopeByKind[item.kind]) &&
      (!unread || item.unread) &&
      [item.title, item.label, item.preview, legacyScanTitle(item)].some((s) =>
        s.toLocaleLowerCase().includes(term),
      ),
  )
}

function legacyScanTitle(item: MailItem) {
  if (item.kind !== 'report' || item.header.kind !== 'Espionage') return ''
  const preview = item.header.preview
  const name = preview?.kind === 'Espionage' && preview.target?.name?.trim()
  return name ? `Scouted ${name}` : 'Espionage scan'
}

const scopeByKind = {
  conversation: 'Conversations',
  report: 'Reports',
  notice: 'Inbox',
  circular: 'Alliance',
  application: 'Alliance',
} satisfies Record<MailItem['kind'], MailScope>
