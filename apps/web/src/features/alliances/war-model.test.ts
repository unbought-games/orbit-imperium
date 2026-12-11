import { expect, it } from 'vitest'
import { warPhase, warEndLabel, type AllianceWar } from './war-model'

const war: AllianceWar = {
  id: 'w',
  declarer: { id: 'a', name: 'Atlas', tag: 'AT' },
  opponent: { id: 'b', name: 'Nova', tag: 'NV' },
  declared_at: 10,
  starts_at: 20,
  ends_at: 160,
  truce_until: 230,
  end_reason: null,
  ended_by: null,
  peace_offered_by: null,
}
it('opens war actions after notice and removes them at the exact peace and truce boundaries', () => {
  expect([19, 20, 159, 160, 229, 230].map((at) => warPhase(war, at))).toEqual([
    'notice',
    'active',
    'active',
    'truce',
    'truce',
    'ended',
  ])
  expect(warPhase({ ...war, ends_at: 15, truce_until: 85 }, 15)).toBe('truce')
})
it('identifies the surrendering side even when that alliance was the declarer', () => {
  expect(warEndLabel({ ...war, end_reason: 'surrender', ended_by: 'a' })).toBe(
    'Atlas surrendered',
  )
  expect(warEndLabel({ ...war, end_reason: 'disbanded', ended_by: 'b' })).toBe(
    'Nova disbanded',
  )
})
