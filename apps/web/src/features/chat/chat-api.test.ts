import { afterEach, expect, it, vi } from 'vitest'
import { readyFixture, id } from '../../test-support/bootstrap'
import { chatApi } from './chat-api'
afterEach(() => vi.unstubAllGlobals())
it('authenticates room reads and sends, and rejects a response addressed to another request', async () => {
  const { snapshot, session } = readyFixture(4)
  const binding = snapshot.view.binding
  const calls: string[] = []
  vi.stubGlobal('fetch', async (path: string, init: RequestInit) => {
    expect(init.credentials).toBe('same-origin')
    expect(init.method).toBe('POST')
    expect(new Headers(init.headers).get('X-CSRF-Token')).toBe(session.csrf)
    const body = JSON.parse(String(init.body))
    expect(body.context.binding).toEqual(binding)
    calls.push(path)
    return Response.json(
      body.action
        ? { command_id: body.command_id }
        : { ...body.context, request_id: id(88), rooms: [], messages: [] },
    )
  })
  const api = chatApi(binding, session.csrf)
  await expect(api.query(null)).rejects.toThrow('did not match')
  await api.command(
    { type: 'Send', room: { type: 'Global' }, body: 'Hello' },
    id(89),
  )
  expect(calls).toEqual([
    '/v1/universes/' + binding.universe + '/chat/query',
    '/v1/universes/' + binding.universe + '/chat/commands',
  ])
})
