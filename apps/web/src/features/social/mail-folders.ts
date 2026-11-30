const contactFolders = ['Friends', 'Requests', 'Blocks'] as const
export const mailScopes = [
  'Inbox',
  'Conversations',
  'Reports',
  'Alliance',
  'Archived',
] as const
export type MailScope = (typeof mailScopes)[number]
type ContactFolder = (typeof contactFolders)[number]
export type MessageCategory = ContactFolder | 'Conversations' | 'Circulars'
export type MailFolder = ContactFolder | MailScope

export function mailFolder(value: unknown): MailFolder | undefined {
  if (value === 'Circulars') return 'Alliance'
  return [...mailScopes, ...contactFolders].find((folder) => folder === value)
}
export function isMailScope(folder: MailFolder): folder is MailScope {
  return mailScopes.some((scope) => scope === folder)
}
