import { expect, it, vi, afterEach } from 'vitest'
import {
  confirmedAllianceView,
  transientAllianceReadCondition,
} from './alliance-read'
import type { components } from '../contracts'
import { HttpError } from '../adapters/http'
import { publicAllianceResource } from './public-alliance'

const universe = '00000000-0000-4000-8000-000000000001'
const alliance = '00000000-0000-4000-8000-000000000002'
const profile = {
  summary: {
    id: alliance,
    universe,
    name: 'Astral Union',
    tag: 'AST',
    member_count: 4,
    recruitment: 'Open',
  },
  public_text: 'A coalition.',
}

afterEach(() => vi.unstubAllGlobals())
it.each([undefined, 'invitation'])(
  'retains the confirmed public profile on a transient failure and clears it on revocation (invitation=%s)',
  async (invitation) => {
    const fetch = vi.fn().mockImplementation(async () => Response.json(profile))
    vi.stubGlobal('fetch', fetch)
    const { store, load } = publicAllianceResource(
      universe,
      alliance,
      invitation,
    )
    const signal = new AbortController().signal
    await load(signal)
    fetch.mockResolvedValueOnce(new Response(null, { status: 503 }))
    await load(signal)
    expect(store.getState()).toMatchObject({
      data: profile,
      condition: 'HTTP 503',
    })
    await load(signal)
    expect(store.getState()).toMatchObject({
      data: profile,
      condition: undefined,
      error: '',
    })
    fetch.mockResolvedValueOnce(new Response(null, { status: 404 }))
    await load(signal)
    expect(store.getState()).toMatchObject({
      data: null,
      condition: 'HTTP 404',
    })
    expect(store.getState().error).toContain('no longer available')
  },
)

it('classifies an unbound Wars refresh as temporary and an empty confirmed war list as authoritative', () => {
  const response = {
    binding: { universe, account: 'a', epoch: 'e', player: 'p' },
    request_id: 'r',
    sampled_at: 0,
    alliance: null,
    applications: [],
    directory: [],
    directory_count: 0,
    wars: [],
  } satisfies components['schemas']['AllianceView']
  expect(confirmedAllianceView(response, 'Wars')).toBe(response)
  try {
    confirmedAllianceView(null, 'Wars')
    expect.unreachable('A missing response cannot replace the list')
  } catch (error) {
    expect(transientAllianceReadCondition(error)).toBe(
      'No Wars response matched the current game session.',
    )
  }
  expect(
    transientAllianceReadCondition(new HttpError(403, 'Forbidden')),
  ).toBeUndefined()
})
