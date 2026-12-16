import { expect, it } from 'vitest'
import { deadline, decision, issued, scene, type Reserve } from './decision'

const v: Reserve = {
  phase: 'mandate',
  stopped: false,
  urgent: true,
  close: Date.UTC(2026, 11, 19, 18),
  end: Date.UTC(2026, 11, 20, 18),
  council: 2,
  independent: 1,
  freight: 0,
  escorts: 0,
  shares: 5,
  cargos: 10,
  cruisers: 4,
  delivered: 0,
  mine: {
    mandate: null,
    resolution: null,
    claim: null,
    delivered: null,
    coordinates: null,
    planet: null,
  },
}

it('keeps a pending claim separate from a vote even when both offer escorts', () => {
  expect(decision('resolution', 'escorts')).toEqual({
    type: 'Referendum',
    round: 'resolution',
    choice: 'escorts',
  })
  expect(decision('claim', 'escorts')).toEqual({
    type: 'Referendum',
    round: 'claim',
    choice: 'escorts',
  })
  expect(decision('mandate', 'escorts')).toBeUndefined()
  expect(decision('claim', 'independent')).toBeUndefined()
  expect(decision('release', 'freight')).toBeUndefined()
  expect(decision('mandate')).toBeUndefined()
})
it('only raises an urgent ballot when this captain can still vote', () => {
  expect(scene(v).priority).toBe(90)
  expect(scene({ ...v, mine: null }).canDecide).toBe(false)
  expect(scene({ ...v, stopped: true }).canDecide).toBe(false)
  const voted = { ...v, mine: { ...v.mine!, mandate: 'independent' as const } }
  expect(scene(voted).canDecide).toBe(false)
  expect(scene(voted).priority).toBeLessThan(50)
  expect(scene({ ...voted, phase: 'resolution' }).canDecide).toBe(true)
  expect(deadline(v.close)).toBe('Dec 19, 18:00 UTC')
})
it('shows the binding result even to a losing voter and defaults a tied or empty council to freight', () => {
  const release = { ...v, phase: 'release' as const }
  expect(issued(release)).toBe('freight')
  expect(issued({ ...release, escorts: 2, freight: 2 })).toBe('freight')
  expect(issued({ ...release, escorts: 2, freight: 1 })).toBe('escorts')
  expect(issued({ ...release, phase: 'claim' })).toBeNull()
})
