import { gameplayBanMessage } from '../client-model/gameplay-ban'
import type { Attempt, BoundView, Command } from '../client-model/commands'
import { dispatchFailure } from '../client-model/dispatch-validation'
import { label } from './format'
// Report preferences update optimistically; only failures need announcement.
// Presence uses the in-memory command ledger, but uncertainty is resolved by
// delivery reconciliation without asking the player to confirm an internal action.
// Keep actual rejections visible, including presence failures.
export function visibleAction(a: Attempt): boolean {
  const command = a.envelope.command
  if (
    command.type === 'World' &&
    (command.action.type === 'ArchiveReport' ||
      command.action.type === 'SetReportHidden' ||
      command.action.type === 'SetReportsHidden' ||
      command.action.type === 'SetReportStarred')
  )
    return a.status === 'uncertain' || a.status === 'rejected'
  return (
    command.type !== 'World' ||
    command.action.type !== 'RecordForegroundPresence' ||
    a.status === 'rejected'
  )
}
type ActionBody = Pick<BoundView['bodies'][number], 'id' | 'kind'>

export function actionLabel(
  command: Command,
  bodies?: readonly ActionBody[],
): string {
  if (command.type === 'World' && command.action.type === 'RenamePlanet') {
    const { body } = command.action
    const kind = bodies?.find((entry) => entry.id === body)?.kind
    return `Rename ${kind?.toLowerCase() ?? 'location'}`
  }
  if (command.type === 'World' && command.action.type === 'ArchiveReport')
    return 'Archive report'
  if (command.type === 'World' && command.action.type === 'SetReportStarred')
    return command.action.starred ? 'Star report' : 'Unstar report'
  if (command.type === 'World' && command.action.type === 'SetReportsHidden')
    return command.action.hidden ? 'Archive reports' : 'Move reports to inbox'
  if (command.type === 'StartManufacture')
    return `${command.quantity} × ${label(command.item.id)}`
  if (command.type === 'World' && command.action.type === 'SetReportHidden')
    return command.action.hidden ? 'Archive report' : 'Move to inbox'
  return label(command.type === 'World' ? command.action.type : command.type)
}
export function actionMessage(a: Attempt): string {
  const command = a.envelope.command
  if (
    command.type === 'World' &&
    (command.action.type === 'EnterVacation' ||
      command.action.type === 'ExitVacation')
  ) {
    if (a.status === 'committed' && a.reconciled)
      return command.action.type === 'EnterVacation'
        ? 'Vacation mode is active.'
        : 'Vacation mode ended. Your production settings have resumed.'
    if (a.receipt?.status === 'Rejected') {
      if (a.receipt.code === 'VacationMinimum')
        return 'The 48-hour minimum has not elapsed yet.'
      if (a.receipt.code === 'VacationBlocked')
        return 'Vacation could not start. Review your current fleets and unfinished work.'
    }
  }
  if (a.status === 'rejected' && a.receipt?.status === 'Rejected') {
    if (a.receipt.code === 'ActorBanned') return gameplayBanMessage
    if (a.receipt.code === 'ReauthenticationRequired')
      return 'Sign out and sign in again, then retry this action within five minutes.'
    if (a.receipt.code === 'AllianceLeader')
      return 'Transfer alliance leadership or disband your alliance before requesting deletion.'
    if (a.receipt.code === 'DeletionDue')
      return 'The deletion deadline has passed.'
  }
  if (command.type === 'StartManufacture' && a.status === 'committed')
    return a.reconciled
      ? 'Order confirmed. Costs shown are for a new order.'
      : 'Order confirmed; awaiting updated resources and queue.'
  if (
    a.status === 'rejected' &&
    a.receipt?.status === 'Rejected' &&
    command.type === 'World' &&
    command.action.type === 'LaunchFleet'
  )
    return `Fleet not sent: ${dispatchFailure(a.receipt.code, command.action.intent)}`
  return a.status === 'committed'
    ? a.reconciled
      ? 'Action confirmed.'
      : 'Action committed; awaiting updated view.'
    : a.status === 'rejected'
      ? `Action rejected: ${a.receipt?.status === 'Rejected' ? label(a.receipt.code) : ''}`
      : a.status === 'uncertain'
        ? 'We’re checking whether this order went through.'
        : a.status === 'pending'
          ? 'Order accepted; awaiting the game result.'
          : 'Submitting action.'
}
export function changedAnnouncements(
  previous: Map<string, string>,
  attempts: Attempt[],
  bodies?: readonly ActionBody[],
): { current: Map<string, string>; message: string } {
  const current = new Map(
    attempts
      .filter(visibleAction)
      .map((a) => [
        a.envelope.command_id,
        `${actionLabel(a.envelope.command, bodies)}: ${actionMessage(a)}`,
      ]),
  )
  return {
    current,
    message: [...current]
      .filter(([id, text]) => previous.get(id) !== text)
      .map(([, text]) => text)
      .join(' '),
  }
}
