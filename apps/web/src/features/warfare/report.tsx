import { Timestamp } from '../../ui/timestamp'
import { useContext } from 'react'
import { ScreenContext } from '../../shell/screen-context'
import { SessionContext } from '../../shell/session-context'
import { readCoordinates } from '../../shell/galaxy-location'
import { CoordinateLink } from '../coordinate-link'
import { MissionLink } from '../salvage/log-link'
import { sighting, timing } from './sighting'

export function WarfareReport({
  note,
  impact,
  className,
}: {
  note: unknown
  impact: unknown
  className: string
}) {
  const screen = useContext(ScreenContext)
  const session = useContext(SessionContext)
  const universe = screen?.universeName ?? session?.universeName
  const body = screen?.body?.id
  if (
    !note ||
    typeof note !== 'object' ||
    !('origin' in note) ||
    !('homecoming' in note)
  )
    return null
  const origin = readCoordinates(note.origin)
  if (!origin) return null
  return (
    <>
      <p className={className}>
        {typeof note.homecoming === 'number' ? (
          <>
            {sighting(
              'ships' in note ? note.ships : null,
              'ship' in note ? note.ship : null,
            )}{' '}
            <Timestamp value={note.homecoming} defaultView="local" />.
            {timing(impact, note.homecoming)}
          </>
        ) : (
          'A probe led the Sons to your planet.'
        )}{' '}
        Scout the raiders’ base at <CoordinateLink at={origin} inline /> before
        striking back.
      </p>
      {body && universe && <MissionLink universe={universe} origin={body} />}
    </>
  )
}
