import { Timestamp } from '../../ui/timestamp'
import { useState } from 'react'
import { useStore } from 'zustand'
import { currentServerTime } from '../../client-model/game-projection'
import { dispatchFailure } from '../../client-model/dispatch-validation'
import { useGameScreen } from '../../shell/screen-context'
import { Button } from '../../ui/button'
import { Select } from '../../ui/form'
import { ErrorDetails } from '../../ui/error-details'
import { label } from '../../ui/format'
import type { components } from '../../contracts'
import { coverage } from './timing'
import styles from './scene.module.css'

type S = components['schemas']
type Hours = NonNullable<S['FleetIntent4']['hold_hours']>
export function Hold({
  world,
  impact,
}: {
  world: S['S001ArrayWorld']
  impact: number
}) {
  const { body, view, model, prepareDispatch } = useGameScreen()
  const now = useStore(model.store, currentServerTime)
  const [hours, setHours] = useState<Hours>(2)
  const [selection, select] = useState('')
  const [result, setResult] = useState<
    { duration: number } | { failure: string; report: string } | 'busy'
  >()
  const available =
    body?.inventories.filter(
      (row) =>
        row.item.kind === 'Ship' &&
        row.item.id !== 'SolarSatellite' &&
        BigInt(row.count) > 0n,
    ) ?? []
  const stack =
    available.find((row) => row.item.id === selection) ?? available[0]
  if (!body || !stack || stack.item.kind !== 'Ship')
    return (
      <p>
        No mobile ships here. Switch origin or build a cargo ship to bring fuel.
      </p>
    )
  const ship = stack.item.id
  const intent: S['FleetIntent4'] = {
    mission: 'Hold',
    origin: body.id,
    destination: {
      type: 'Body',
      id: world.planet,
      expected_owner: world.player,
      expected_kind: 'Planet',
    },
    speed_percent: 100,
    hold_hours: hours,
    cargo: { metal: '0', crystal: '0', deuterium: '0' },
    ships: [
      { ship_type: ship, count: stack.count, owner: view.binding.player },
    ],
  }
  async function quote() {
    setResult('busy')
    try {
      const terms = await model.world({ type: 'FleetQuote', intent })
      if (!terms || !('duration_ms' in terms))
        throw Error('Missing flight duration')
      setResult({ duration: terms.duration_ms })
    } catch (error) {
      setResult({
        failure: dispatchFailure(error, intent),
        report: [
          'S001_ARRAY_HOLD',
          'Quote Hold',
          error instanceof Error ? error.message : 'Quote unavailable',
          import.meta.env.ORBIT_CLIENT_BUILD || 'development',
        ].join('\n'),
      })
    }
  }
  const timing =
    result && result !== 'busy' && 'duration' in result
      ? coverage(now, result.duration, hours, impact)
      : null
  return (
    <>
      <p>
        Hold over the array from {body.name}. You need friendship or a shared
        alliance.
      </p>
      <div className={styles.actions}>
        <Select
          aria-label="Ships to defend"
          value={ship}
          disabled={result === 'busy'}
          onChange={(e) => {
            select(e.target.value)
            setResult(undefined)
          }}
        >
          {available.map((row) => (
            <option key={row.item.id} value={row.item.id}>
              {row.count} × {label(row.item.id)}
            </option>
          ))}
        </Select>
        <Select
          aria-label="Hold length"
          value={hours}
          disabled={result === 'busy'}
          onChange={(e) => {
            setHours(Number(e.target.value) as Hours)
            setResult(undefined)
          }}
        >
          {[1, 2, 4, 8, 16, 32].map((n) => (
            <option key={n} value={n}>
              {n}h Hold
            </option>
          ))}
        </Select>
        <Button
          size="small"
          variant={timing?.covers ? 'secondary' : 'primary'}
          disabled={result === 'busy'}
          onClick={quote}
        >
          {result === 'busy' ? 'Checking…' : 'Check flight'}
        </Button>
      </div>
      {result && result !== 'busy' && 'failure' in result && (
        <div role="alert">
          {result.failure} Try a fuel run instead.{' '}
          <ErrorDetails report={result.report} />
        </div>
      )}
      {timing && (
        <>
          <p>
            Depart before{' '}
            <strong>
              <Timestamp value={timing.deadline} defaultView="local" />
            </strong>{' '}
            at full speed.{' '}
            {timing.late
              ? 'Too late from here. Try a closer world.'
              : timing.covers
                ? 'A launch now covers impact.'
                : 'You would leave early. Choose a longer Hold or depart later.'}
          </p>
          {timing.covers && (
            <div className={styles.actions}>
              <Button
                size="small"
                onClick={() =>
                  prepareDispatch({
                    coordinates: world.coordinates,
                    targetKind: 'planet',
                    mission: 'Hold',
                    holdHours: hours,
                    ships: { [ship]: stack.count },
                    speed: 100,
                  })
                }
              >
                Review Hold
              </Button>
            </div>
          )}
        </>
      )}
    </>
  )
}
