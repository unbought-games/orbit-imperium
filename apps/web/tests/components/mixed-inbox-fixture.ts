import type { Page } from './fixture'
import { id } from '../../src/test-support/bootstrap'
import type {} from './report-triage.scenario'

export async function installMixedInbox(page: Page) {
  await page.evaluate(
    ({ peer, message, circular, alliance }) => {
      const { port, view } = window.reportTriage
      const conversation = {
        contact: {
          player: peer,
          username: 'Vega',
          blocked: false,
          accepted: true,
          request: null,
          requested_by: null,
        },
        latest: {
          id: message,
          sender: peer,
          sequence: '1',
          body: 'Convoy arrived.',
          sent_at: view.as_of_ms - 3 * 86_400_000,
        },
        unread: true,
      }
      const notice = {
        id: circular,
        alliance,
        alliance_name: 'Deep Space',
        alliance_tag: 'DS',
        sender: peer,
        sender_name: 'Vega',
        body: 'Escort assignments',
        sent_at: view.as_of_ms,
        read: false,
      }
      let hiddenThread = false,
        hiddenCircular = false
      port.socialQuery = async (context, query) => {
        if (
          ![
            'Conversations',
            'Circulars',
            'ArchivedConversations',
            'ArchivedCirculars',
          ].includes(query.type)
        )
          throw Error('Unexpected inbox query ' + query.type)
        return structuredClone({
          ...context,
          conversations:
            query.type ===
            (hiddenThread ? 'ArchivedConversations' : 'Conversations')
              ? [conversation]
              : [],
          circulars:
            query.type === (hiddenCircular ? 'ArchivedCirculars' : 'Circulars')
              ? [notice]
              : [],
          messages: [],
          contacts: [],
          contact: null,
          next_cursor: null,
        })
      }
      port.markInboxRead = async (context, targets) => {
        const reports: string[] = []
        for (const target of targets) {
          if (target.type === 'ReadReport') reports.push(target.report)
          else if (
            target.type === 'Read' &&
            target.player === peer &&
            target.message === message
          )
            conversation.unread = false
          else if (
            target.type === 'ReadCircular' &&
            target.circular === circular
          )
            notice.read = true
          else throw Error('Unexpected inbox read target ' + target.type)
        }
        return port.markReportsRead!(context, reports)
      }
      port.socialCommand = async (_context, { command_id, action }) => {
        if (action.type === 'ArchiveInbox' || action.type === 'RestoreInbox') {
          window.reportTriage.inboxMoveAttempts++
          const hidden = action.type === 'ArchiveInbox'
          for (const target of action.targets) {
            if (
              target.type === 'Conversation' &&
              target.player === peer &&
              target.message === message
            )
              hiddenThread = hidden
            else if (target.type === 'Circular' && target.circular === circular)
              hiddenCircular = hidden
            else if (target.type === 'Report') {
              const row = window.reportTriage.headers.find(
                (row) => row.id === target.report,
              )
              if (!row || (hidden && row.starred))
                throw Error('Unexpected report move')
              row.hidden = hidden
            } else throw Error('Unexpected inbox move target')
          }
          view.viewer_revision = String(Number(view.viewer_revision) + 1)
          return {
            command_id,
            message: null,
            viewer_revision: view.viewer_revision,
          }
        }
        if (
          (action.type === 'Hide' ||
            action.type === 'Restore' ||
            action.type === 'Read') &&
          action.player === peer &&
          action.message === message
        ) {
          if (action.type === 'Read') conversation.unread = false
          else hiddenThread = action.type === 'Hide'
        } else if (
          (action.type === 'HideCircular' ||
            action.type === 'RestoreCircular' ||
            action.type === 'ReadCircular') &&
          action.circular === circular
        ) {
          if (action.type === 'ReadCircular') notice.read = true
          else hiddenCircular = action.type === 'HideCircular'
        } else throw Error('Unexpected inbox command ' + action.type)
        return { command_id, message: null }
      }
    },
    { peer: id(201), message: id(202), circular: id(203), alliance: id(204) },
  )
}
