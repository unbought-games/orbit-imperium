import { afterEach, expect, it, vi } from 'vitest'
import { openingRequest, readSignalBeat } from './opening-api'

const id = '00000000-0000-4000-8000-000000000001'
const binding = { account: id, player: id, universe: id, epoch: id }
afterEach(() => vi.unstubAllGlobals())

it.each([
  [null, null, false, false],
  ['signal', null, true, false],
  ['vigil', { source_id: id, player: id, at_ms: 123 }, true, true],
  ['salvage', { source_id: id, player: null, at_ms: 456 }, true, true],
] as const)(
  'derives access and an existing observation from the season receipt',
  async (beat, discovery, open, observed) => {
    vi.stubGlobal('fetch', async () => Response.json({ beat, discovery }))
    await expect(openingRequest(binding, 'csrf', 'status')).resolves.toEqual({
      beat,
      open,
      observed,
    })
  },
)
it.each([
  {},
  { beat: ['signal'], discovery: null },
  { beat: 'unknown', discovery: null },
  { beat: 'signal', discovery: {} },
])('fails closed on an invalid opening response', async (value) => {
  vi.stubGlobal('fetch', async () => Response.json(value))
  await expect(openingRequest(binding, 'csrf', 'status')).rejects.toThrow(
    'Invalid contract data',
  )
})

it.each([null, 'signal', 'vigil', 'salvage'])(
  'only transmits hints during the signal beat (%s)',
  async (beat) => {
    const fetch = vi.fn(async () => Response.json({ beat, discovery: null }))
    vi.stubGlobal('fetch', fetch)
    await expect(readSignalBeat(binding, 'csrf')).resolves.toBe(
      beat === 'signal',
    )
    expect(fetch).toHaveBeenCalledWith(
      `/v1/universes/${id}/opening/status`,
      expect.objectContaining({ method: 'POST' }),
    )
  },
)
