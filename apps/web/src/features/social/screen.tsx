import { useEffect, useRef, useState } from 'react'
import { useNavigate, useSearch } from '@tanstack/react-router'
import { bindingKey } from '../../client-model/commands'
import type { SocialController, SocialView } from '../../client-model/social'
import { routeTarget } from '../../shell/route-target'
import { resolveDestination } from '../../shell/routes'
import { useProfilePlayers } from '../../shell/player-profiles-context'
import { useGameScreen } from '../../shell/screen-context'
import type { MessagesSearch } from '../../shell/page-search'
import { Reports } from '../reports'
import {
  isMailScope,
  type MessageCategory as Tab,
  type MailFolder,
} from './mail-folders'
import { useSocial } from './use-social'
import { MessagesView, tabQuery } from './messages-view'
import { MailHeader } from './mail-header'
import { useMailSession } from './social-session'
import { Mailbox } from './mail-inbox'
import styles from './mailbox.module.css'
function useReadPosition(
  controller: SocialController,
  player: string | undefined,
  history: SocialView | null,
  busy: boolean,
) {
  const marked = useRef('')
  const latest = history?.messages.at(-1)?.id
  useEffect(() => {
    if (
      busy ||
      !player ||
      !latest ||
      history?.contact?.player !== player ||
      document.hidden ||
      marked.current === latest
    )
      return
    const state = controller.store.getState()
    if (state.pending || state.busy) return
    marked.current = latest
    void controller.markRead(player, latest).then((ok) => {
      if (!ok) marked.current = ''
    })
  }, [controller, player, latest, history, busy])
}
export function MessagesScreen() {
  const { view } = useGameScreen()
  return <Workspace key={bindingKey(view.binding)} />
}
function Workspace() {
  const { model, view, route, body, universeName, prepareDispatch } =
    useGameScreen()
  const search = useSearch({ strict: false }) as MessagesSearch
  const [composeRequest, setComposeRequest] = useState(0)
  const navigate = useNavigate()
  const target = routeTarget(universeName, 'messages', body?.id)
  const go = (next: MessagesSearch) =>
    void navigate({ ...target, search: next, hash: true })
  const canReport =
    !!body &&
    resolveDestination(
      { universe: view.binding.universe, body: body.id, page: 'reports' },
      view,
    ).available
  const reportRoute = route.page === 'reports'
  const folder: MailFolder = reportRoute
    ? 'Reports'
    : (search.folder ??
      (search.player
        ? 'Conversations'
        : search.circular
          ? 'Circulars'
          : 'Inbox'))
  const change = (next: MailFolder) => {
    void navigate({
      ...target,
      search: next === 'Inbox' ? {} : { folder: next },
      resetScroll: false,
    })
  }
  const inList =
    !reportRoute &&
    !search.player &&
    !search.circular &&
    !search.report &&
    isMailScope(folder)
  const { setInboxFilter } = useMailSession()
  const showResults = () => {
    setInboxFilter('all')
    change('Inbox')
  }
  const reportContent = reportRoute || !!search.report
  const socialTab = search.player
    ? 'Conversations'
    : search.circular
      ? 'Circulars'
      : !isMailScope(folder)
        ? folder
        : 'Conversations'
  return (
    <div className={styles.workspace}>
      <Mailbox
        scope={isMailScope(folder) ? folder : 'Inbox'}
        reportsAvailable={canReport}
        active={inList}
        renderHeader={(mark, canMark) => (
          <MailHeader
            folder={folder}
            change={change}
            inList={inList}
            reports={canReport}
            mark={mark}
            canMark={canMark}
            showResults={showResults}
            compose={(player) => {
              if (player === search.player) setComposeRequest((n) => n + 1)
              go({ player, compose: true })
            }}
          />
        )}
      >
        {reportContent ? (
          <>
            {canReport && body ? (
              <Reports
                model={model}
                universe={universeName}
                origin={body.id}
                item={reportRoute ? route.item : (search.report ?? null)}
                onDraft={prepareDispatch}
                fromInbox={!reportRoute}
                returnToReportsFilter={!reportRoute && folder === 'Reports'}
              />
            ) : (
              <p>Reports are unavailable in this universe.</p>
            )}
          </>
        ) : (
          <SocialWorkspace
            tab={socialTab}
            search={search}
            go={go}
            composeRequest={composeRequest}
          />
        )}
      </Mailbox>
    </div>
  )
}
function SocialWorkspace({
  tab,
  search,
  go,
  composeRequest,
}: {
  composeRequest: number
  tab: Tab
  search: MessagesSearch
  go: (search: MessagesSearch) => void
}) {
  const { view } = useGameScreen()
  const { controller, state, drafts } = useSocial(search.player)
  useEffect(() => {
    if (!search.player) void controller.list(tabQuery(tab))
  }, [controller, tab, search.player])
  useProfilePlayers([
    ...(state.list?.conversations.map((c) => c.contact.player) ?? []),
    ...(state.list?.contacts.map((c) => c.player) ?? []),
    ...(state.list?.circulars.map((c) => c.sender) ?? []),
    ...(state.history?.contact ? [state.history.contact.player] : []),
  ])
  useReadPosition(
    controller,
    search.player,
    state.history,
    state.busy || !!state.pending,
  )
  useEffect(() => {
    if (
      search.circular &&
      state.list?.next_cursor &&
      !state.loading &&
      !state.error &&
      !state.list.circulars.some((c) => c.id === search.circular)
    )
      void controller.moreList()
  }, [controller, search.circular, state.list, state.loading, state.error])
  const select = (player?: string) =>
    go(
      player
        ? {
            player,
            compose: true,
            folder: search.folder === 'Inbox' ? 'Inbox' : 'Conversations',
          }
        : search.folder === 'Inbox'
          ? {}
          : { folder: 'Conversations' },
    )
  return (
    <MessagesView
      key={composeRequest}
      drafts={drafts}
      controller={controller}
      state={state}
      self={view.binding.player}
      player={search.player}
      tab={tab}
      select={select}
      compose={search.compose}
      circular={search.circular}
      circularBackLabel={
        search.folder === 'Circulars' ? 'Back to circulars' : 'Back to inbox'
      }
      closeCircular={() =>
        go(search.folder === 'Circulars' ? { folder: 'Circulars' } : {})
      }
      backLabel={
        search.folder === 'Inbox' ? 'Back to inbox' : 'Back to conversations'
      }
    />
  )
}
