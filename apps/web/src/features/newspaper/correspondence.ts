import type { Action, Notice } from './model'

export type Correspondence = Extract<Notice, { type: 'Interview' }>

export function conversationTitle(thread: Correspondence) {
  const personal = thread.replies.reduce(
    (mode, message) => (message.from_writer ? message.personal : mode),
    thread.personal,
  )
  return personal ? 'Personal note' : 'Request for comment'
}

export function conversationSummary(thread: Correspondence) {
  const last = thread.replies.at(-1)
  const personal = last ? last.personal : thread.personal
  const outgoing = last ? !last.from_writer : thread.from_player
  const kind = personal ? 'Personal note' : 'Request for comment'
  return {
    title: thread.muted === undefined ? kind : thread.byline,
    label: thread.muted === undefined ? 'Interview' : 'Newspaper',
    preview: [
      thread.muted === undefined ? thread.byline : outgoing ? 'You' : kind,
      last?.body ?? thread.question,
    ].join(' · '),
    at: last?.sent_at ?? thread.created_at,
  }
}

export function responseAction(
  thread: Correspondence,
  body: string,
  onRecord: boolean,
): Action {
  const interview = thread.interview
  // Older servers only accept on-record replies. Never downgrade a private reply.
  if (thread.muted === undefined && onRecord)
    return { type: 'Reply', interview, body }
  return { type: 'Respond', interview, body, on_record: onRecord }
}
