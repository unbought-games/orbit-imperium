import { useSetAtom } from 'jotai'
import { bindingKey } from '../../client-model/commands'
import { directChatRequest } from '../chat/chat-navigation'
import styles from './social.module.css'
import { routeTarget } from '../../shell/route-target'
import { useParams } from '@tanstack/react-router'
import { useContext } from 'react'
import { SessionContext, type GameSession } from '../../shell/session-context'
import { Link } from '../../ui/link'
type Props = { player: string; name: string }
export function MessagePlayerLink(props: Props) {
  const session = useContext(SessionContext)
  if (
    !session ||
    session.view.protocol !== 4 ||
    session.view.binding.player === props.player
  )
    return null
  return <GameMessagePlayerLink {...props} session={session} />
}

// Public report profiles render without a game router or session.
function GameMessagePlayerLink({
  player,
  name,
  session,
}: Props & { session: GameSession }) {
  const { body } = useParams({ strict: false })
  const openDirect = useSetAtom(directChatRequest)
  const enabled = session.view.capabilities.some(
    (c) => c.capability === 'LiveChat' && c.enabled,
  )
  return (
    <>
      {enabled && (
        <button
          type="button"
          data-close-popover=""
          aria-label={`Chat with ${name}`}
          onClick={(event) =>
            openDirect({
              binding: bindingKey(session.view.binding),
              href: window.location.href,
              keyboard: event.detail === 0,
              player,
              name,
            })
          }
        >
          Chat
        </button>
      )}
      <Link
        data-message-player
        className={styles.playerLink}
        {...routeTarget(
          session.universeName,
          'messages',
          body ?? session.view.bodies[0]?.id,
        )}
        search={{ player }}
        title={`Message ${name}`}
        aria-label={`Message ${name}`}
      >
        {enabled ? 'Send mail' : 'Send message'}
      </Link>
    </>
  )
}
