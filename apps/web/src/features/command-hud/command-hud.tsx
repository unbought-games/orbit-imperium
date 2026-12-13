import { useAtomValue } from 'jotai'
import { signalPhase } from '../opening/signal'
import { usePlayerIdentity } from '../../shell/player-profiles-context'
import { useIdentityTitle } from '../../client-model/use-identity-title'
import { useHudChat } from '../chat/use-hud-chat'
import { ChatPreview } from '../chat/chat-preview'
import { TutorialAdvisor } from '../tutorial/advisor'
import { BriefingLink } from '../tutorial/briefing-link'
import { ReleaseAnnouncement } from '../announcements/release-announcement'
import type { DispatchDraft } from '../missions'
import { useEffect, useRef } from 'react'
import { createPortal } from 'react-dom'
import { useLocation, useNavigate } from '@tanstack/react-router'
import { useGameSession } from '../../shell/session-context'
import { bindingKey } from '../../client-model/commands'
import { useCommandHud } from './use-command-hud'
import { CommandOrb } from './hud-controls'
import { HudToasts } from './hud-toasts'
import { hudToastViews } from './notification-history'
import { HudPanel } from './hud-panel'
import { routeTarget } from '../../shell/route-target'
import { incomingThreats } from './model'
import styles from './hud.module.css'
type HudProps = {
  quietReading?: boolean
  readingLog?: boolean
  body?: string
  onDraft: (draft: DispatchDraft) => void
}
export function CommandHud({
  body,
  onDraft,
  quietReading,
  readingLog,
}: HudProps) {
  const { view } = useGameSession()
  return view.protocol === 4 ? (
    <LiveCommandHud
      key={bindingKey(view.binding)}
      body={body}
      quietReading={quietReading || readingLog}
      readingLog={readingLog}
      onDraft={onDraft}
    />
  ) : null
}
function LiveCommandHud({ body, onDraft, quietReading, readingLog }: HudProps) {
  const { model, universeName, view } = useGameSession()
  const identity = usePlayerIdentity(view.binding.player)
  const title = useIdentityTitle(identity?.title)
  const signal = useAtomValue(signalPhase)
  const hud = useCommandHud(model)
  const chatEnabled = view.capabilities.some(
    (c) => c.capability === 'LiveChat' && c.enabled,
  )
  const chatPanel = useHudChat(model, hud, chatEnabled)
  const navigate = useNavigate()
  const layer = useRef<HTMLDivElement>(null)
  const href = useLocation({ select: (location) => location.href })
  useEffect(() => {
    hud.select(null)
  }, [href])
  return createPortal(
    <div
      className={styles.surface}
      data-mission-log={readingLog || undefined}
      data-command-hud
      data-reading={quietReading || undefined}
    >
      <div
        ref={layer}
        className={styles.hudLayer}
        aria-label="Live command HUD"
      >
        <HudToasts
          model={model}
          notices={hudToastViews(hud.state, hud.toasts)}
          onOpen={(target) => {
            if (target.kind === 'application') {
              hud.dismiss(target)
              void navigate(
                routeTarget(
                  universeName,
                  'alliance',
                  body,
                  `applications/${target.id}`,
                ),
              )
            } else hud.select(target)
          }}
          onDismiss={hud.dismiss}
          focusFallback={() =>
            layer.current
              ?.querySelector<HTMLButtonElement>('[data-testid="command-orb"]')
              ?.focus({ preventScroll: true })
          }
        />
        <TutorialAdvisor
          suspended={!!signal || !!quietReading || hud.selection !== null}
          onOpenCommands={() => hud.select('inbox')}
        >
          {(tutorialProps, tutorialSpeaking) => (
            // Threats, tutorial guidance and Command uplink take priority over news.
            <ReleaseAnnouncement
              account={view.binding.account}
              suspended={
                !!signal ||
                !!quietReading ||
                hud.selection !== null ||
                tutorialProps !== undefined ||
                incomingThreats(hud.state).length > 0
              }
            >
              {(announcementProps, announcing) => (
                <CommandOrb
                  chatPreview={
                    chatEnabled &&
                    !quietReading &&
                    !hud.selection && (
                      <ChatPreview
                        panel={chatPanel}
                        universe={universeName}
                        hideSnippet={
                          tutorialSpeaking ||
                          announcing ||
                          incomingThreats(hud.state).length > 0 ||
                          hud.toasts.length > 0
                        }
                      />
                    )
                  }
                  hud={hud}
                  address={title.address}
                  triggerProps={tutorialProps ?? announcementProps}
                  showCaption={
                    !quietReading && !tutorialSpeaking && !announcing
                  }
                />
              )}
            </ReleaseAnnouncement>
          )}
        </TutorialAdvisor>
      </div>
      <HudPanel
        chatPanel={chatEnabled ? chatPanel : undefined}
        hud={hud}
        model={model}
        universe={universeName}
        body={body}
        onDraft={onDraft}
        headingAction={
          <BriefingLink appearance="button" onClick={() => hud.select(null)} />
        }
      />
    </div>,
    document.body,
  )
}
