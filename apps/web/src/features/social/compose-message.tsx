import { CircularRecipient, CircularDraft } from './compose-circular'
import { useEffect, useRef, useState } from 'react'
import { Dialog } from '@base-ui/react/dialog'
import {
  ArrowLeft,
  ArrowRight,
  Search,
  SquarePen,
  UserRound,
  X,
} from 'lucide-react'
import { Button } from '../../ui/button'
import { Input } from '../../ui/form'
import { ErrorBannerSlot } from '../../ui/error-banner'
import { LoadingRegion } from '../../ui/loading-region'
import { useRankings } from '../use-rankings'
import { useGameScreen } from '../../shell/screen-context'
import { PlayerName } from '../player-name'
import { MailProblem } from './mail-problem'
import styles from './mailbox.module.css'

function Recipients({
  select,
  input,
  chooseCircular,
}: {
  select: (id: string) => void
  chooseCircular: () => void
  input: React.RefObject<HTMLInputElement | null>
}) {
  const { model, view } = useGameScreen()
  useEffect(() => {
    input.current?.focus()
  }, [input])
  const ranking = useRankings(model, view.binding.player)
  const rows = ranking.window.rows.filter(
    (p) => p.player !== view.binding.player,
  )
  return (
    <>
      <label className={styles.search}>
        <Search size={16} />
        <Input
          ref={input}
          aria-label="Find a recipient"
          placeholder="Search players by name"
          value={ranking.search}
          onChange={(e) => ranking.filter(e.target.value)}
        />
      </label>
      {!ranking.search.trim() && <CircularRecipient choose={chooseCircular} />}
      <LoadingRegion
        className={styles.recipientResults}
        loading={ranking.loading && !ranking.data}
        label="Loading players"
      >
        {rows.map((p) => (
          <button
            key={p.player}
            type="button"
            className={styles.recipient}
            onClick={() => select(p.player)}
          >
            <UserRound size={16} aria-hidden="true" />
            <PlayerName
              player={p.player}
              fallback={p.username}
              interactive={false}
              linkAlliance={false}
            />
            <ArrowRight size={16} aria-hidden="true" />
          </button>
        ))}
        {ranking.data && !rows.length && <p>No matching players.</p>}
        {ranking.window.start > 0 && (
          <Button
            variant="ghost"
            onClick={() =>
              ranking.browse(Math.max(0, ranking.window.start - 50))
            }
          >
            Previous players
          </Button>
        )}
        {ranking.window.start + ranking.window.rows.length <
          ranking.window.count && (
          <Button
            variant="ghost"
            onClick={() => ranking.browse(ranking.window.start + 50)}
          >
            More players
          </Button>
        )}
      </LoadingRegion>
      {ranking.error && (
        <MailProblem
          message="The player directory couldn’t load. Try again."
          site="MAIL-RECIPIENTS"
          operation="Load the recipient directory"
          condition={ranking.error}
          retry={ranking.refresh}
        />
      )}
    </>
  )
}
export function ComposeMessage({
  iconOnly = false,
  select,
  onCircular,
}: {
  iconOnly?: boolean
  select: (id: string) => void
  onCircular: () => void
}) {
  const { model } = useGameScreen()
  const [circular, setCircular] = useState(false)
  const [open, setOpen] = useState(false)
  const input = useRef<HTMLInputElement>(null)
  return (
    <Dialog.Root
      open={open}
      onOpenChange={(next) => {
        setOpen(next)
        if (next) setCircular(false)
      }}
    >
      <Dialog.Trigger
        aria-label="Compose"
        title="Compose"
        render={
          <Button
            size={iconOnly ? 'icon-large' : 'compact'}
            variant={iconOnly ? 'ghost' : 'primary'}
          />
        }
      >
        <SquarePen size={16} aria-hidden="true" />
        {!iconOnly && 'Compose'}
      </Dialog.Trigger>
      <Dialog.Portal>
        <Dialog.Backdrop className={styles.backdrop} />
        <Dialog.Popup className={styles.popup} initialFocus={input}>
          <ErrorBannerSlot model={model} surface="dialog" />
          <div className={styles.masthead}>
            <div className={styles.actions}>
              {circular && (
                <Button
                  variant="ghost"
                  size="icon-touch"
                  aria-label="Choose another recipient"
                  onClick={() => setCircular(false)}
                >
                  <ArrowLeft size={16} />
                </Button>
              )}
              <Dialog.Title>
                {circular ? 'Alliance circular' : 'New message'}
              </Dialog.Title>
            </div>
            <Dialog.Close
              render={
                <Button variant="ghost" size="icon-touch" aria-label="Close" />
              }
            >
              <X size={16} />
            </Dialog.Close>
          </div>
          {circular ? (
            <CircularDraft
              sent={() => {
                setOpen(false)
                onCircular()
              }}
            />
          ) : (
            <>
              <Recipients
                chooseCircular={() => setCircular(true)}
                input={input}
                select={(id) => {
                  setOpen(false)
                  select(id)
                }}
              />
            </>
          )}
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  )
}
