import { afterEach, expect, it, vi } from 'vitest'
import { briefing, readBriefing } from './actions'

const id = '00000000-0000-4000-8000-000000000001'
const binding = { universe: id, account: id, player: id, epoch: id }
afterEach(() => vi.unstubAllGlobals())

it('returns to Galaxy for a missing installation without hiding relief errors', async () => {
  vi.stubGlobal('fetch', async () =>
    Response.json({ code: 'NotFound' }, { status: 404 }),
  )
  await expect(readBriefing(binding, 'csrf')).resolves.toBeNull()
  await expect(
    briefing(binding, 'csrf', { type: 'ClaimRelief' }),
  ).rejects.toMatchObject({ status: 404 })
})
it('keeps a temporary failure retryable in the mission log', async () => {
  vi.stubGlobal('fetch', async () =>
    Response.json({ code: 'Unavailable' }, { status: 503 }),
  )
  await expect(readBriefing(binding, 'csrf')).rejects.toMatchObject({
    status: 503,
  })
})
