import type { Coordinator } from '../../client-model/coordinator'
import { sameBinding } from '../../client-model/commands'
import { commandId } from '../../adapters/command-id'
import type { SocialAction } from '../../client-model/social'
import type { MailItem } from './mail-items'

/** A retry must never consume a newer message or newly arrived report. */
export function inboxReadTargets(rows: MailItem[]) {
  const reports: string[] = []
  const messages: Extract<SocialAction, { type: 'Read' | 'ReadCircular' }>[] =
    []
  for (const item of rows) {
    if (!item.unread) continue
    if (item.kind === 'report') reports.push(item.id)
    else if (item.kind === 'conversation')
      messages.push({ type: 'Read', player: item.id, message: item.message })
    else messages.push({ type: 'ReadCircular', circular: item.id })
  }
  return { reports, messages }
}
export async function markInboxRead(
  model: Coordinator,
  targets: ReturnType<typeof inboxReadTargets>,
) {
  const binding = model.binding
  if (!binding) throw Error('Inbox membership is unavailable')
  if (targets.reports.length) await model.markReportsRead(targets.reports)
  for (const action of targets.messages) {
    if (!model.binding || !sameBinding(binding, model.binding))
      throw Error('Inbox membership changed')
    const result = await model.socialCommand({
      command_id: commandId(crypto),
      action,
    })
    if (!result) throw Error('The message read receipt was not confirmed')
  }
}
