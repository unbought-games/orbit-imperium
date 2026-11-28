import { socialFolder, type MailFolder } from '../features/social/mail-folders'

export type MessagesSearch = {
  compose?: boolean
  player?: string
  report?: string
  circular?: string
  folder?: MailFolder
}
export function validateMessagesSearch(
  search: Record<string, unknown>,
): MessagesSearch {
  const result: MessagesSearch = {}
  const folder =
    search.folder === 'Inbox' || search.folder === 'Reports'
      ? search.folder
      : socialFolder(search.folder)
  if (folder) result.folder = folder
  for (const key of ['player', 'report', 'circular'] as const) {
    const id = search[key]
    if (id === undefined) continue
    if (
      typeof id !== 'string' ||
      !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(
        id,
      )
    )
      throw new Error(`This address contains an invalid ${key}.`)
    result[key] = id
    break
  }
  if (result.player && search.compose === true) result.compose = true
  return result
}
export { allianceSearch as validateAllianceSearch } from '../client-model/recruitment'

/** Keep page context while removing the retired funding-planet query. */
export function withoutBodySearch(
  search: Record<string, unknown>,
): Record<string, unknown> {
  return Object.fromEntries(
    Object.entries(search).filter(([key]) => key !== 'body'),
  )
}
