import { CircularRecipient, CircularDraft } from './compose-circular'
import { useStore } from 'zustand'
import { activeGameplayBanUntil } from '../../client-model/game-projection'
import { useRef, useState } from 'react'
import { PlayerPicker } from './player-picker'
import { Dialog } from '@base-ui/react/dialog'
import { ArrowLeft, SquarePen, X } from 'lucide-react'
import { Button } from '../../ui/button'
import { ErrorBannerSlot } from '../../ui/error-banner'
import { useGameScreen } from '../../shell/screen-context'
import styles from './mailbox.module.css'

export function ComposeMessage({
  iconOnly = false,
  select,
  onCircular,
}: {
  iconOnly?: boolean
  select: (id: string) => void
  onCircular: () => void
}) {
  const { model, view } = useGameScreen()
  const banned = useStore(
    model.store,
    (state) => activeGameplayBanUntil(state) !== null,
  )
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
        disabled={banned}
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
              banned={banned}
              sent={() => {
                setOpen(false)
                onCircular()
              }}
            />
          ) : (
            <>
              <PlayerPicker
                model={model}
                self={view.binding.player}
                errorSite="MAIL-RECIPIENTS"
                beforeResults={
                  <CircularRecipient choose={() => setCircular(true)} />
                }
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
