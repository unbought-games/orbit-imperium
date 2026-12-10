import type { components } from '../../contracts'
import { Text } from '../../ui/typography'
import { CoordinateLink } from '../coordinate-link'
import { artifactNames } from './actions'
type Outcome=components['schemas']['MissionOutcomePayload4']

export function SalvageReport({payload}:{payload:Outcome}){
  const find=payload.salvage
  const route=payload.route_observation
  return <>
    {find?.buoy&&<Text>Recovered a Sons claim buoy. Return to {find.buoy.name}, <CoordinateLink at={find.buoy.coordinates} label="buoy return address" inline/>.</Text>}
    {find?.artifact&&<Text>{artifactNames[find.artifact]} {payload.kind==='Returned'?'delivered. Open the salvage log in Galaxy.':'aboard the recycler.'}{find.artifact==='tile'?' Two red marks flank a dark circle on its face.':''}</Text>}
    {route&&<Text>{route.completed?`Observed angle ${route.angle} at ${new Date(route.observed_at).toISOString().slice(11,19)} UTC. ${route.fixes.length?`Charted ${route.fixes.join(' and ')}.`:'This angle was already charted.'}`:'Probe recalled before observation.'} {route.tile==='returned'?'Your tile was returned.':route.tile==='used'?'One ceramic tile was used.':''}</Text>}
  </>
}
