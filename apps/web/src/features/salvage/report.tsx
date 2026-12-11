import { useContext } from 'react'
import { ScreenContext } from '../../shell/screen-context'
import { routeTarget } from '../../shell/route-target'
import { Link } from '../../ui/link'
import type { components } from '../../contracts'
import { Text } from '../../ui/typography'
import { CoordinateLink } from '../coordinate-link'
import { artifactNames } from './actions'
type Outcome = components['schemas']['MissionOutcomePayload4']

export function SalvageReport({ payload }: { payload: Outcome }) {
  const screen = useContext(ScreenContext)
  const find = payload.salvage
  const route = payload.route_observation
  return (
    <>
      {find?.buoy && (
        <Text>
          Recovered a Sons claim buoy. Return to {find.buoy.name},{' '}
          <CoordinateLink
            at={find.buoy.coordinates}
            label="buoy return address"
            inline
          />
          .
        </Text>
      )}
      {find?.artifact && (
        <Text>
          {artifactNames[find.artifact]}{' '}
          {payload.kind === 'Returned' ? (
            <>
              delivered.{' '}
              {screen?.body && (
                <Link
                  {...routeTarget(
                    screen.universeName,
                    'galaxy',
                    screen.body.id,
                  )}
                  hash="salvage-log"
                >
                  Open salvage log
                </Link>
              )}
            </>
          ) : (
            'aboard the recycler.'
          )}
          {find.artifact === 'tile' && payload.kind === 'Harvested'
            ? ' Two red marks flank a dark circle on its face.'
            : ''}
        </Text>
      )}
      {route && (
        <Text>
          {route.completed
            ? `Observed angle ${route.angle} at ${new Date(route.observed_at).toISOString().slice(11, 19)} UTC. ${route.fixes.length ? `Recorded ${route.fixes.length === 1 ? 'fix' : 'fixes'} ${route.fixes.join(' and ')}.` : 'This angle was already charted.'}`
            : 'Probe recalled before observation.'}{' '}
          {route.tile === 'returned'
            ? 'Your tile was returned.'
            : route.tile === 'used'
              ? 'One ceramic tile was used.'
              : ''}
        </Text>
      )}
    </>
  )
}
