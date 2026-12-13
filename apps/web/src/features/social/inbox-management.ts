import type { components } from '../../contracts'
import type { Binding } from '../../client-model/commands'
import type { Coordinator } from '../../client-model/coordinator'
import { sameBinding } from '../../client-model/commands'
import type { InboxSocialRead } from '../../client-model/social'
import { changeReportSelection } from '../report-cleanup'
import type { MailItem } from './mail-items'

export type InboxPort = Pick<
  Coordinator,
  | 'binding'
  | 'send'
  | 'store'
  | 'markInboxRead'
  | 'newCommandId'
  | 'socialCommand'
>

export const mailKey = (row: MailItem) =>
  row.kind === 'conversation'
    ? row.kind + '/' + row.id + '/' + row.message
    : row.kind + '/' + row.id
export const canArchive = (row: MailItem) =>
  row.kind !== 'application' &&
  (row.kind !== 'report' || row.header.hidden || !row.header.starred)

/** A retry must never consume a newer message or newly arrived report. */
export function inboxReadTargets(rows: MailItem[]) {
  const reports: string[] = []
  const messages: InboxSocialRead[] = []
  for (const item of rows) {
    if (!item.unread) continue
    if (item.kind === 'report') reports.push(item.id)
    else if (item.kind === 'conversation')
      messages.push({ type: 'Read', player: item.id, message: item.message })
    else if (item.kind === 'notice')
      messages.push({ type: 'ReadPressNotice', notice: item.id })
    else if (item.kind === 'application')
      messages.push({ type: 'ReadApplication', application: item.id })
    else messages.push({ type: 'ReadCircular', circular: item.id })
  }
  return { reports, messages }
}
type MoveTarget = components['schemas']['InboxMoveTarget']
function archiveTargets(rows: MailItem[]) {
  const reports: string[] = []
  const messages: MoveTarget[] = []
  for (const row of rows.filter(canArchive)) {
    if (row.kind === 'report') reports.push(row.id)
    else if (row.kind === 'conversation')
      messages.push({
        type: 'Conversation',
        player: row.id,
        message: row.message,
      })
    else if (row.kind === 'notice')
      messages.push({
        type: 'PressNotice',
        notice: row.id,
      })
    else if (row.kind === 'circular')
      messages.push({
        type: 'Circular',
        circular: row.id,
      })
  }
  return { reports, messages }
}

export type InboxWork = { binding?: Binding } & (
  | { action: 'read'; reports: string[]; messages: InboxSocialRead[] }
  | {
      action: 'archive' | 'restore'
      reports: string[]
      messages: MoveTarget[]
      commandId?: string
    }
)
export function inboxWork(
  rows: MailItem[],
  action: InboxWork['action'],
): InboxWork {
  if (action === 'read') return { action, ...inboxReadTargets(rows) }
  return { action, ...archiveTargets(rows) }
}

/** Consume only acknowledged steps. Retry resumes at the original recipient and message. */
export async function applyInboxWork(model: InboxPort, work: InboxWork) {
  if (!model.binding) throw Error('Inbox membership is unavailable')
  const binding = (work.binding ??= model.binding)
  if (!sameBinding(binding, model.binding))
    throw Error('Inbox membership changed')
  if (work.action === 'read') {
    while (work.reports.length || work.messages.length) {
      if (!model.binding || !sameBinding(binding, model.binding))
        throw Error('Inbox membership changed')
      const reports = work.reports.slice(0, 10_000)
      const messages = work.messages.slice(0, 10_000 - reports.length)
      await model.markInboxRead(reports, messages)
      work.reports.splice(0, reports.length)
      work.messages.splice(0, messages.length)
    }
    return
  }
  // Up to 500 conversation targets, including peer and message UUIDs, fit the
  // 64 KiB social command envelope. Reuse the command ID after a lost reply.
  while (work.messages.length) {
    const reports = work.reports.slice(0, 500)
    const messages = work.messages.slice(0, 500 - reports.length)
    const command_id = work.commandId ?? (await model.newCommandId())
    work.commandId = command_id
    if (!model.binding || !sameBinding(binding, model.binding))
      throw Error('Inbox membership changed')
    const result = await model.socialCommand({
      command_id,
      action: {
        type: work.action === 'archive' ? 'ArchiveInbox' : 'RestoreInbox',
        targets: [
          ...messages,
          ...reports.map((report) => ({ type: 'Report' as const, report })),
        ],
      },
    })
    if (!result) throw Error('Inbox move was not confirmed')
    work.messages.splice(0, messages.length)
    work.reports.splice(0, reports.length)
    work.commandId = undefined
  }
  while (work.reports.length) {
    // World commands share a 16 KiB limit with the foreground presence envelope.
    const batch = work.reports.slice(0, 250)
    if (!model.binding || !sameBinding(binding, model.binding))
      throw Error('Inbox membership changed')
    await changeReportSelection(model, batch, work.action === 'archive')
    work.reports.splice(0, batch.length)
  }
}
