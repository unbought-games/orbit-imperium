import { ChatPanel } from '../chat/chat-panel'
import type { HudChat } from '../chat/use-hud-chat'
import { ErrorBannerSlot } from '../../ui/error-banner'
import { connectionStatus } from '../../client-model/connection-status'
import type { DispatchDraft } from '../missions'
import {
  useLayoutEffect,
  useRef,
  type ReactNode,
  type CSSProperties,
} from 'react'
import { AnimatePresence, motion, useIsPresent } from 'motion/react'
import { ArrowLeft, MessageCircle, Radio, Shield, X } from 'lucide-react'
import type { Coordinator } from '../../client-model/coordinator'
import { currentServerTime } from '../../client-model/game-projection'
import { Button, ButtonLink } from '../../ui/button'
import { containSheetFocus } from '../../ui/action-sheet-focus'
import { lockSheetDocument } from '../../ui/action-sheet-effects'
import { ResourceSummary } from '../../ui/number-value'
import { useVisualViewport } from '../../ui/use-visual-viewport'
import { useReducedMotion } from '../../ui/use-reduced-motion'
import { routeTarget } from '../../shell/route-target'
import { IncomingFleet } from '../incoming-fleet'
import { arrivalCountdown } from '../mission-presentation'
import { HudInbox } from './hud-inbox'
import { HudReport } from './hud-report'
import { HudMessage } from './hud-message'
import { incomingThreats, incomingKey, noticeContent, noticeKey } from './model'
import type { CommandHudState } from './use-command-hud'
import styles from './hud.module.css'
type HudPanelProps = {
  hud: CommandHudState
  model: Coordinator
  universe: string
  body?: string
  onDraft: (draft: DispatchDraft) => void
  headingAction?: ReactNode
  chatPanel?: HudChat
}
export function HudPanel(props: HudPanelProps) {
  return (
    <AnimatePresence>
      {props.hud.selection !== null && <OpenHudPanel {...props} />}
    </AnimatePresence>
  )
}
function OpenHudPanel({
  hud,
  model,
  universe,
  body,
  onDraft,
  headingAction,
  chatPanel,
}: HudPanelProps) {
  const connection = connectionStatus(hud.state)
  const viewport = useVisualViewport()
  const present = useIsPresent()
  const reducedMotion = useReducedMotion()
  const ref = useRef<HTMLDialogElement>(null)
  const title = useRef<HTMLHeadingElement>(null)
  const inboxScroll = useRef(0)
  const selected = hud.selection
  const chatting = selected === 'chat'
  const detail = selected && typeof selected === 'object' ? selected : null
  const selectionKey = detail ? noticeKey(detail) : selected
  const close = () => hud.select(null)
  useLayoutEffect(() => {
    const dialog = ref.current
    if (!dialog) return
    inboxScroll.current = 0
    const unlock = lockSheetDocument()
    dialog.showModal()
    return () => {
      dialog.close()
      unlock()
    }
  }, [])
  useLayoutEffect(() => {
    if (!selectionKey) return
    if (ref.current)
      ref.current.scrollTop = selectionKey === 'inbox' ? inboxScroll.current : 0
    title.current?.focus({ preventScroll: true })
  }, [selectionKey])
  const content = detail ? noticeContent(hud.state, detail) : null
  const threats = incomingThreats(hud.state)
  const view = hud.state.view
  const fleet =
    detail?.kind === 'incoming'
      ? threats.find((f) => incomingKey(f) === detail.id)
      : null
  return (
    <motion.dialog
      ref={ref}
      className={styles.dialog}
      data-closing={!present || undefined}
      initial={reducedMotion ? false : { opacity: 0, y: 24, scale: 0.96 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      exit={{ opacity: 0, y: 24, scale: 0.96 }}
      transition={{
        duration: reducedMotion ? 0 : present ? 0.6 : 0.4,
        ease: present ? [0.16, 1, 0.3, 1] : [0.4, 0, 1, 1],
      }}
      data-chat={chatting || undefined}
      style={
        chatting
          ? ({
              '--chat-viewport-height': `${viewport.height}px`,
              '--chat-viewport-bottom': `${Math.max(0, window.innerHeight - viewport.height - viewport.top)}px`,
            } as CSSProperties)
          : undefined
      }
      data-tone={content?.tone ?? 'champagne'}
      aria-labelledby="command-hud-title"
      onCancel={(event) => {
        if (event.target !== event.currentTarget) return
        event.preventDefault()
        close()
      }}
      onClose={(event) => {
        if (event.target === event.currentTarget) close()
      }}
      onKeyDown={
        chatting
          ? (event) => {
              if (event.currentTarget.contains(event.target as Node))
                containSheetFocus(event)
            }
          : undefined
      }
      onClick={(event) => {
        if (event.target === event.currentTarget) close()
      }}
    >
      <div className={styles.dialogInterior} inert={!present}>
        <header className={styles.dialogHeader}>
          {selected && selected !== 'inbox' ? (
            <Button
              type="button"
              variant="ghost"
              className={styles.backToList}
              onClick={() => hud.select('inbox')}
            >
              <ArrowLeft size={16} aria-hidden="true" />
              {chatting ? 'Command uplink' : 'Back to list'}
            </Button>
          ) : (
            <span className={styles.eyebrow}>
              <Radio size={12} />
              COMMAND NETWORK
            </span>
          )}
          <button type="button" aria-label="Close command HUD" onClick={close}>
            <X size={20} />
          </button>
        </header>
        <div className={styles.titleRow}>
          <h2 id="command-hud-title" ref={title} tabIndex={-1}>
            {selected === 'inbox'
              ? 'Command uplink'
              : chatting
                ? 'Chat'
                : (content?.title ?? 'Intelligence')}
          </h2>
          {!chatting && (
            <div className={styles.headingAction}>
              {headingAction}
              {chatPanel && selected === 'inbox' && (
                <Button
                  type="button"
                  variant="secondary"
                  size="small"
                  onClick={() => chatPanel.open()}
                >
                  <MessageCircle size={16} aria-hidden="true" />
                  Chat
                  {chatPanel.unread > 0
                    ? ` (${chatPanel.unread > 99 ? '99+' : chatPanel.unread})`
                    : ''}
                </Button>
              )}
            </div>
          )}
        </div>
        {!chatting && !connection && !hud.state.stale && (
          <div className={styles.signal}>
            <span />
            <span />
            <span />
            <span />
            <span />
            SECURE CONNECTION
          </div>
        )}
        <ErrorBannerSlot model={model} surface="dialog" />
        <div className={styles.panelContent}>
          {chatting && chatPanel && (
            <ChatPanel panel={chatPanel} model={model} />
          )}
          {selected && !chatting && (
            <HudInbox
              hud={hud}
              model={model}
              universe={universe}
              body={body}
              scrollRoot={ref}
              close={close}
              onSelect={(target) => {
                inboxScroll.current = ref.current?.scrollTop ?? 0
                hud.select(target)
              }}
            />
          )}
          {detail?.kind === 'report' ? (
            <HudReport
              key={detail.id}
              model={model}
              report={detail.id}
              onDraft={onDraft}
              universe={universe}
              body={body}
              close={close}
            />
          ) : detail?.kind === 'conversation' || detail?.kind === 'circular' ? (
            <HudMessage
              key={noticeKey(detail)}
              model={model}
              target={detail}
              universe={universe}
              body={body}
              close={close}
            />
          ) : detail?.kind === 'incoming' ? (
            <>
              {fleet && view?.protocol === 4 ? (
                <IncomingFleet
                  fleet={fleet}
                  view={view}
                  now={currentServerTime(hud.state)}
                  origin={body}
                />
              ) : (
                <p>
                  This approach is no longer present in the latest server view.
                </p>
              )}
              <div className={styles.panelActions}>
                <ButtonLink
                  {...routeTarget(universe, 'fleets', fleet?.target ?? body)}
                  onClick={close}
                >
                  View fleet activity
                </ButtonLink>
              </div>
            </>
          ) : detail?.kind === 'command' ? (
            <>
              <p className={styles.noticeText}>
                {content?.detail ??
                  'This order has been confirmed. Open your activity to see its current state.'}
              </p>
              {content?.deadline !== undefined && (
                <p>
                  Arrival:{' '}
                  {arrivalCountdown(
                    content.deadline,
                    currentServerTime(hud.state),
                  )}
                </p>
              )}
              {content?.costs && <ResourceSummary value={content.costs} />}
              <div className={styles.panelActions}>
                <ButtonLink
                  {...routeTarget(
                    universe,
                    content?.icon === 'spy' || content?.icon === 'fleet'
                      ? 'fleets'
                      : 'overview',
                    content?.body ?? body,
                  )}
                  onClick={close}
                >
                  View activity
                </ButtonLink>
              </div>
            </>
          ) : null}
        </div>
        {!chatting && (
          <footer className={styles.dialogFooter}>
            <span>ORBIT / COMMAND NETWORK</span>
            <span>
              ENCRYPTED <Shield size={10} />
            </span>
          </footer>
        )}
      </div>
    </motion.dialog>
  )
}
