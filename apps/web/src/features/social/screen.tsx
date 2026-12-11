import { useStore } from 'zustand'
import { activeGameplayBanUntil } from '../../client-model/game-projection'
import { useEffect, useRef, useState } from 'react'
import { InboxNotice } from '../newspaper/inbox'
import { usePress } from '../newspaper/data'
import { useNavigate, useSearch } from '@tanstack/react-router'
import { bindingKey } from '../../client-model/commands'
import type { SocialController, SocialView } from '../../client-model/social'
import { routeTarget } from '../../shell/route-target'
import { resolveDestination } from '../../shell/routes'
import { useProfilePlayers } from '../../shell/player-profiles-context'
import { useGameScreen } from '../../shell/screen-context'
import type { MessagesSearch } from '../../shell/page-search'
import { useReportReturn } from '../use-report-return'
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
  const press = usePress()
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
    : (search.folder ?? (search.player ? 'Conversations' : 'Inbox'))
  const change = (next: MailFolder) => {
    void navigate({
      ...target,
      search: next === 'Inbox' ? {} : { folder: next },
      resetScroll: false,
    })
  }
  const inList =
    !(reportRoute && route.item) &&
    !search.player &&
    !(press && search.notice) &&
    !search.circular &&
    !search.report &&
    isMailScope(folder)
  const { setInboxFilter } = useMailSession()
  const showResults = () => {
    setInboxFilter('all')
    change('Inbox')
  }
  const reportId = reportRoute ? route.item : search.report
  const returnFolder =
    folder === 'Archived' || folder === 'Reports' ? folder : 'Inbox'
  const reportReturn = useReportReturn(
    universeName,
    body?.id ?? '',
    !reportRoute,
    returnFolder,
  )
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
        onOpenReport={reportReturn.rememberList}
        renderHeader={(actions, selecting, disabled) => (
          <MailHeader
            folder={folder}
            change={change}
            inList={inList}
            reports={canReport}
            actions={actions}
            selecting={selecting}
            disabled={disabled}
            showResults={showResults}
            compose={(player) => {
              if (player === search.player) setComposeRequest((n) => n + 1)
              go({ player, compose: true, folder })
            }}
          />
        )}
      >
        {reportId ? (
          <>
            {canReport && body ? (
              <Reports
                model={model}
                universe={universeName}
                origin={body.id}
                item={reportId}
                backToList={reportReturn.backToList}
                onArchiveCommitted={reportReturn.onCommitted}
                onDraft={prepareDispatch}
                fromInbox={!reportRoute}
                returnFolder={
                  folder === 'Archived' || folder === 'Reports'
                    ? folder
                    : 'Inbox'
                }
              />
            ) : (
              <p>Reports are unavailable in this universe.</p>
            )}
          </>
        ) : press && search.notice ? (
          <InboxNotice
            key={search.notice}
            id={search.notice}
            archived={folder === 'Archived'}
            back={() => change(folder)}
            backLabel={
              folder === 'Archived' ? 'Back to archive' : 'Back to inbox'
            }
          />
        ) : (
          <SocialWorkspace
            tab={socialTab}
            folder={folder}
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
  folder,
  search,
  go,
  composeRequest,
}: {
  composeRequest: number
  tab: Tab
  folder: MailFolder
  search: MessagesSearch
  go: (search: MessagesSearch) => void
}) {
  const { view, model } = useGameScreen()
  const banned = useStore(
    model.store,
    (state) => activeGameplayBanUntil(state) !== null,
  )
  const { controller, state, drafts } = useSocial(search.player)
  useEffect(() => {
    if (!search.player)
      void controller.list(
        tab === 'Circulars' && folder === 'Archived'
          ? { type: 'ArchivedCirculars', cursor: null, limit: 30 }
          : tabQuery(tab),
      )
  }, [controller, tab, folder, search.player])
  useProfilePlayers([
    ...(state.list?.conversations.map((c) => c.contact.player) ?? []),
    ...(state.list?.contacts.map((c) => c.player) ?? []),
    ...(state.list?.circulars.flatMap((c) =>
      !c.automated && c.sender ? [c.sender] : [],
    ) ?? []),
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
  const back = () => go(folder === 'Inbox' ? {} : { folder })
  const select = (player?: string) =>
    player ? go({ player, compose: true, folder }) : back()
  const backLabel =
    folder === 'Alliance'
      ? 'Back to alliance messages'
      : 'Back to ' + folder.toLowerCase()
  return (
    <MessagesView
      key={composeRequest}
      banned={banned}
      drafts={drafts}
      controller={controller}
      state={state}
      self={view.binding.player}
      player={search.player}
      tab={tab}
      select={select}
      compose={search.compose}
      circular={search.circular}
      circularBackLabel={backLabel}
      closeCircular={back}
      backLabel={backLabel}
    />
  )
}
