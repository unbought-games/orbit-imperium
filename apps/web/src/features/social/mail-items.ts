import type { MailScope } from './mail-folders'
import type { SocialMailbox } from '../../client-model/social-mailbox'
import type { components } from '../../contracts'
import { orbReportGlance } from '../command-hud/report-glance'
import { reportKindLabel, reportPreview } from '../report-preview'
import { MessagesSquare, Megaphone, UserRoundPlus } from 'lucide-react'

type Header = components['schemas']['ReportHeader4']
export function mailItems(
  mailbox: SocialMailbox | null,
  reports: Header[],
  viewer: string,
  names?: Record<string, string>,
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
  const observations = reports
    .filter((r) => !r.hidden)
    .map((r) => {
      const glance = orbReportGlance(r, viewer)
      return {
        kind: 'report' as const,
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
        facts: reportPreview(r.preview)
          .facts.filter((f) => typeof f !== 'string')
          .slice(0, 1),
      }
    })
  return [...direct, ...circulars, ...applications, ...observations].sort(
    (a, b) =>
      b.at - a.at || a.kind.localeCompare(b.kind) || a.id.localeCompare(b.id),
  )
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
      (scope === 'Inbox' || scope === scopeByKind[item.kind]) &&
      (!unread || item.unread) &&
      [item.title, item.label, item.preview].some((s) =>
        s.toLocaleLowerCase().includes(term),
      ),
  )
}

const scopeByKind = {
  conversation: 'Conversations',
  report: 'Reports',
  circular: 'Alliance',
  application: 'Alliance',
} satisfies Record<MailItem['kind'], MailScope>
