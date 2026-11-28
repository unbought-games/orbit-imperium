export const socialFolders = [
  'Conversations',
  'Circulars',
  'Friends',
  'Requests',
  'Blocks',
] as const
export type MessageCategory = (typeof socialFolders)[number]
export type MailFolder = MessageCategory | 'Inbox' | 'Reports'
export function socialFolder(value: unknown): MessageCategory | undefined {
  return socialFolders.find((folder) => folder === value)
}

export const mailScopes = [
  'Inbox',
  'Conversations',
  'Reports',
  'Circulars',
] as const
export type MailScope = (typeof mailScopes)[number]
export function isMailScope(folder: MailFolder): folder is MailScope {
  return mailScopes.some((scope) => scope === folder)
}
