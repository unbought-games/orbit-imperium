import { describe, expect, it } from 'vitest'
import { surveyChart } from './survey'

const fix = (angle: number) => ({ angle, at: 100, player: 'pilot' })
const three = [fix(1), fix(3), fix(4)]
const incoming = {
  mission: 'Espionage',
  leg: 'Returning',
  target: {
    name: '',
    address: '',
    kind: 'EmptyPosition',
    coordinates: { galaxy: 1, system: 101, position: 2 },
  },
} as const

describe('Shared System 101 route', () => {
  it('names the missing angle in the next window, then offers only that launch', () => {
    const waiting = surveyChart({ first_angle: 3, fixes: three }, [])
    expect(waiting.ready).toEqual([])
    expect(waiting.next.map((a) => a.angle)).toEqual([2])
    expect(waiting.recorded).toBe(3)
    const open = surveyChart({ first_angle: 1, fixes: three }, [])
    expect(open.ready.map((a) => a.angle)).toEqual([2])
  })
  it('tracks a returning probe separately from charts credited to the whole universe', () => {
    const flight = surveyChart({ first_angle: 1, fixes: three }, [incoming])
    expect(flight.recorded).toBe(3)
    expect(flight.ready).toEqual([])
    expect(flight.inFlight.map((a) => a.flight)).toEqual(['Returning'])
    const finished = surveyChart(
      { first_angle: 1, fixes: [...three, fix(2)] },
      [incoming],
    )
    expect(finished.recorded).toBe(4)
    expect(finished.ready).toEqual([])
    expect(finished.inFlight).toHaveLength(1)
  })
  it('does not confuse an unrelated espionage mission with a survey', () => {
    const chart = surveyChart({ first_angle: 1, fixes: [] }, [
      {
        ...incoming,
        target: {
          ...incoming.target,
          coordinates: { galaxy: 1, system: 10, position: 2 },
        },
      },
    ])
    expect(chart.ready.map((a) => a.angle)).toEqual([1, 2])
    expect(chart.inFlight).toEqual([])
  })
})
