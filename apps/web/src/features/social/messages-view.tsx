import { gameplayBanMessage } from '../../client-model/gameplay-ban'
import { ReaderBack, ReaderHeading } from './mail-letter'
import { MessageCircle, UsersRound, UserRoundPlus, Ban } from 'lucide-react'
import { type MessageCategory as Tab } from './mail-folders'
import { MailProblem } from './mail-problem'
import { EmptyState } from '../../ui/empty-state'
import { DirectReader } from './direct-reader'
import { CircularReader } from './circular-reader'
import type { SocialController, SocialQuery } from '../../client-model/social'
import { Button } from '../../ui/button'
import { PlayerName } from '../player-name'
import { ContactActions } from './contact-actions'
import type { useMessageDrafts } from './use-message-drafts'
import styles from './social.module.css'
export function tabQuery(tab: Tab): SocialQuery {
  return tab === 'Conversations' || tab === 'Circulars'
    ? { type: tab, cursor: null, limit: 30 }
    : { type: 'Contacts', kind: tab, cursor: null, limit: 30 }
}

/** The message workspace renders controller state independently of route and polling ownership. */
export function MessagesView({
  drafts,
  controller,
  state,
  self,
  player,
  tab,
  select,
  compose = false,
  banned = false,
  circular,
  closeCircular,
  circularBackLabel = 'Back to inbox',
  backLabel = 'Back to conversations',
}: {
  compose?: boolean
  banned?: boolean
  circular?: string
  circularBackLabel?: string
  closeCircular?: () => void
  backLabel?: string
  drafts: ReturnType<typeof useMessageDrafts>
  controller: SocialController
  state: ReturnType<SocialController['store']['getState']>
  self: string
  player?: string
  tab: Tab
  select: (player?: string) => void
}) {
  const busy = banned || state.busy || !!state.pending
  const run = controller.run.bind(controller)
  const history = state.history
  const selectedCircular = state.list?.circulars.find(
    (item) => item.id === circular,
  )
  return (
    <section
      className={styles.workspace}
      data-thread={!!player}
      aria-label="Messages and friends"
    >
      {state.error && (
        <MailProblem
          message={
            state.error === 'ActorBanned'
              ? gameplayBanMessage
              : 'Messages couldn’t be updated. Try again.'
          }
          site="MAIL-SOCIAL"
          operation={player ? 'Update conversation' : `Update ${tab}`}
          condition={state.error}
          label="Retry messages"
          retry={() => {
            if (player) void controller.history('newer', true)
            else void controller.list()
          }}
        />
      )}
      {state.pending && !state.busy && (
        <Button onClick={() => void controller.retry()}>
          Retry pending action
        </Button>
      )}
      {tab === 'Conversations' ? (
        history?.contact && history.contact.player === player ? (
          <DirectReader
            key={player}
            history={history}
            controller={controller}
            state={state}
            drafts={drafts}
            self={self}
            compose={compose}
            banned={banned}
            back={() => select()}
            backLabel={backLabel}
          />
        ) : (
          <>
            <ReaderHeading
              title="Conversation"
              back={<ReaderBack label={backLabel} onClick={() => select()} />}
            />
            {state.historyRequest && <p role="status">Loading messages…</p>}
          </>
        )
      ) : tab === 'Circulars' ? (
        selectedCircular ? (
          <CircularReader
            key={selectedCircular.id}
            item={selectedCircular}
            controller={controller}
            back={closeCircular ?? (() => select())}
            backLabel={circularBackLabel}
            self={self}
            reply={select}
            banned={banned}
          />
        ) : (
          <>
            <ReaderHeading
              title="Circular"
              back={
                <ReaderBack
                  label={circularBackLabel}
                  onClick={closeCircular ?? (() => select())}
                />
              }
            />
            {state.loading || state.list?.next_cursor ? (
              <p role="status">Loading circular…</p>
            ) : (
              state.list && <p>This circular is no longer in your mailbox.</p>
            )}
          </>
        )
      ) : (
        <div className={styles.list} aria-label={tab}>
          {state.loading && <p role="status">Loading…</p>}
          {!!state.list?.contacts.length && (
            <h3 className={styles.directoryHeading}>
              {tab === 'Blocks' ? 'Blocked players' : tab}
            </h3>
          )}
          {state.list?.contacts.map((c) => (
            <article key={c.player} className={styles.card}>
              <div className={styles.contactHeader}>
                <PlayerName player={c.player} fallback={c.username} />
                <div className={styles.actions}>
                  <Button
                    variant="secondary"
                    size="small"
                    aria-label={`Message ${c.username}`}
                    onClick={() => select(c.player)}
                  >
                    <MessageCircle size={16} aria-hidden="true" />
                    Message
                  </Button>
                  <ContactActions
                    contact={c}
                    self={self}
                    run={run}
                    busy={busy}
                  />
                </div>
              </div>
              {c.request && !c.accepted && (
                <p>
                  {c.requested_by === self
                    ? 'Friend request sent'
                    : 'Wants to be your friend'}
                </p>
              )}
            </article>
          ))}
          {!state.loading &&
            state.list &&
            ![
              state.list.conversations,
              state.list.contacts,
              state.list.circulars,
            ].some((a) => a.length) && (
              <EmptyState
                variant="compact"
                icon={
                  tab === 'Blocks'
                    ? Ban
                    : tab === 'Requests'
                      ? UserRoundPlus
                      : UsersRound
                }
                title={`No ${tab.toLowerCase()} yet.`}
                description={
                  tab === 'Friends'
                    ? 'Open a player profile to send a friend request.'
                    : tab === 'Requests'
                      ? 'Incoming and outgoing friend requests appear here.'
                      : tab === 'Blocks'
                        ? 'Players you block appear here.'
                        : undefined
                }
              />
            )}
          {state.list?.next_cursor && (
            <Button
              variant="secondary"
              disabled={state.loading}
              onClick={() => void controller.moreList()}
            >
              Load more
            </Button>
          )}
        </div>
      )}
    </section>
  )
}
