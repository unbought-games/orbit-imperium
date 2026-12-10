import { universeApi } from './api-path'
import { dispatchObservationPort } from './dispatch-observations'
import { bootstrapTarget } from '../client-model/bootstrap-target'
import { progressionOptionsLoader } from './progression-options'
import { checkClientBuild } from './client-update'
import { socialQuery, socialCommand } from './social'
import { allianceQuery, allianceCommand } from './alliances'
import { resetAnalytics } from './optional-services'
import type { Bootstrap } from '../client-model/bootstrap'
import { ContractDataError, decodeResponse } from '../client-model/schema'
import type {
  GamePort,
  BoundQuote,
  BoundReceipt,
  BoundView,
  BoundSettings,
  BindingCandidate,
} from '../client-model/commands'
import type { components } from '../contracts'
export type Session = components['schemas']['Session']
export type View = components['schemas']['GameView']
export class HttpError extends Error {
  constructor(
    public status: number,
    public code: string,
    public retryAfterMs = 0,
  ) {
    super(code)
  }
}
/** Retry-After permits delay-seconds or an HTTP date. Invalid values must not poison deadlines. */
export function retryDelay(value: string | null) {
  if (!value) return 0
  if (/^\d+(?:\.\d+)?$/.test(value.trim())) {
    const delay = Number(value) * 1000
    return Number.isFinite(delay) ? delay : 0
  }
  const deadline = Date.parse(value)
  return Number.isFinite(deadline) ? Math.max(0, deadline - Date.now()) : 0
}

export async function request(
  path: string,
  method = 'GET',
  body?: unknown,
  csrf?: string,
  timeoutMs = 10000,
  headers: Record<string, string> = {},
): Promise<unknown> {
  const res = await fetch(path, {
    method,
    signal: AbortSignal.timeout(timeoutMs),
    credentials: 'same-origin',
    headers: {
      'Content-Type': 'application/json',
      ...(csrf ? { 'X-CSRF-Token': csrf } : {}),
      ...headers,
    },
    ...(body ? { body: JSON.stringify(body) } : {}),
  })
  return readJsonResponse(res)
}

export async function readJsonResponse(res: Response): Promise<unknown> {
  checkClientBuild(res)
  if (!res.ok) {
    const problem: unknown = await res.json().catch(() => null)
    const error = new HttpError(
      res.status,
      typeof problem === 'object' && problem && 'code' in problem
        ? String(problem.code)
        : 'Request failed',
      retryDelay(res.headers.get('Retry-After')),
    )
    if (problem && typeof problem === 'object' && 'game_code' in problem)
      error.message = String(problem.game_code)
    throw error
  }
  if (res.status === 204) return null
  try {
    return await res.json()
  } catch (error) {
    if (error instanceof SyntaxError) throw new ContractDataError('JSON')
    throw error
  }
}
const bootstrapHeaders = {
  'X-Orbit-Bootstrap-Tutorial': '1',
  'X-Orbit-View-Metadata': '1',
  'X-Orbit-Live-Chat': '1',
  'X-Orbit-Debris-Settings': '1',
}

export const http = {
  async bootstrap() {
    const target =
      typeof location === 'undefined'
        ? undefined
        : bootstrapTarget(location.pathname)
    return decodeResponse<Bootstrap>(
      'Bootstrap',
      await request('/v1/bootstrap', 'GET', undefined, undefined, 10000, {
        ...bootstrapHeaders,
        ...(target ? { 'X-Orbit-Universe': target } : {}),
      }),
    )
  },
  // Allow the existing credential budget plus server game preparation and transit.
  async loginBootstrap(name: string, password: string) {
    return decodeResponse<Bootstrap>(
      'Bootstrap',
      await request(
        '/v1/session?bootstrap=true',
        'POST',
        { name, password },
        undefined,
        20000,
        bootstrapHeaders,
      ),
    )
  },
  async signupBootstrap(
    name: string,
    password: string,
    recruitment?: components['schemas']['RecruitmentIntent'],
  ) {
    return decodeResponse<Bootstrap>(
      'Bootstrap',
      await request(
        '/v1/registration?bootstrap=true',
        'POST',
        { name, password, ...(recruitment ? { recruitment } : {}) },
        undefined,
        20000,
        bootstrapHeaders,
      ),
    )
  },
  async registration() {
    return decodeResponse<{ enabled: boolean }>(
      'RegistrationStatus',
      await request('/v1/registration'),
    )
  },
  async signup(name: string, password: string) {
    return decodeResponse<Session>(
      'Session',
      await request('/v1/registration', 'POST', { name, password }),
    )
  },
  async session() {
    return decodeResponse<Session>('Session', await request('/v1/session'))
  },
  async login(name: string, password: string) {
    return decodeResponse<Session>(
      'Session',
      await request('/v1/session', 'POST', { name, password }),
    )
  },
  async renewSession(csrf: string) {
    await request('/v1/session/renew', 'POST', undefined, csrf, 30000)
  },
  async logout(csrf: string) {
    resetAnalytics()
    await request('/v1/session', 'DELETE', undefined, csrf)
  },
}

const reportPreviewHeaders = { 'X-Orbit-Report-Preview': '1' }

export function gamePort(csrf: string): GamePort {
  const progressionOptions = progressionOptionsLoader(
    async (context, requests) => {
      if (requests.length === 1)
        return [
          decodeResponse<
            import('../client-model/commands').BoundProgressionOptions
          >(
            'GameProgressionOptions',
            await request(
              `${universeApi(context.binding.universe)}/progression-options`,
              'POST',
              { context, request: requests[0] },
              csrf,
            ),
          ),
        ]
      const result = decodeResponse<
        components['schemas']['BoundProgressionOptionsBatch']
      >(
        'BoundProgressionOptionsBatch',
        await request(
          `${universeApi(context.binding.universe)}/progression-options/bulk`,
          'POST',
          { context, requests },
          csrf,
        ),
      )
      return result.options.map((option) => ({
        ...option,
        sampled_at: result.sampled_at,
        ...(result.progress ? { progress: result.progress } : {}),
      }))
    },
  )
  return {
    observeDispatch: dispatchObservationPort(csrf),
    socialQuery: (context, query) =>
      socialQuery(context.binding, csrf, query, context.request_id),
    socialCommand: (context, command) =>
      socialCommand(context.binding, csrf, command, context.request_id),
    allianceQuery: (context, query) =>
      allianceQuery(context.binding, csrf, query, context.request_id),
    allianceCommand: (context, command) =>
      allianceCommand(context.binding, csrf, command, context.request_id),
    async rankings(context) {
      return decodeResponse(
        'Rankings',
        await request(
          `${universeApi(context.binding.universe)}/rankings`,
          'POST',
          context,
          csrf,
          10000,
          { 'X-Orbit-Alliance-Presentation': '1' },
        ),
      )
    },
    async world(context, query) {
      return decodeResponse(
        'BoundWorld4',
        await request(
          `${universeApi(context.binding.universe)}/world`,
          'POST',
          { context, ...query },
          csrf,
        ),
      )
    },
    async simulate(context, inputs) {
      return decodeResponse(
        'SimulationResponse',
        await request(
          `${universeApi(context.binding.universe)}/combat-simulation`,
          'POST',
          { context, inputs },
          csrf,
          60000,
        ),
      )
    },
    async reports(context, cursor, includeHidden = false, query) {
      return decodeResponse(
        'BoundReports4',
        await request(
          `${universeApi(context.binding.universe)}/reports`,
          'POST',
          {
            context,
            cursor,
            kind: query?.kind ?? null,
            filter: query?.filter,
            limit: query?.limit ?? 50,
            include_hidden:
              includeHidden ||
              query?.filter.hidden === true ||
              !!query?.filter.shared_only,
          },
          csrf,
          10000,
          {
            ...reportPreviewHeaders,
            ...(query?.filter.unread_only
              ? { 'X-Orbit-Report-Arrivals': '1' }
              : {}),
          },
        ),
      )
    },
    async markInboxRead(context, targets) {
      return decodeResponse(
        'ReportsReadResult',
        await request(
          `${universeApi(context.binding.universe)}/inbox/read`,
          'POST',
          { context, targets },
          csrf,
          10000,
          reportPreviewHeaders,
        ),
      )
    },
    async markReportsRead(context, reports) {
      return decodeResponse(
        'ReportsReadResult',
        await request(
          `${universeApi(context.binding.universe)}/reports/read`,
          'POST',
          { context, reports },
          csrf,
          10000,
          reportPreviewHeaders,
        ),
      )
    },
    async report(context, id) {
      return decodeResponse(
        'BoundReport4',
        await request(
          `${universeApi(context.binding.universe)}/reports/${id}`,
          'POST',
          context,
          csrf,
          10000,
          reportPreviewHeaders,
        ),
      )
    },
    async currentBinding(u, id) {
      return decodeResponse<BindingCandidate>(
        'GameBindingCandidate',
        await request(`${universeApi(u)}/binding?request_id=${id}`),
      )
    },
    progressionOptions,
    async view(context, minimumViewerRevision) {
      return decodeResponse<BoundView>(
        'GameView',
        await request(
          `${universeApi(context.binding.universe)}/overview`,
          'POST',
          context,
          csrf,
          10000,
          {
            'X-Orbit-View-Metadata': '1',
            'X-Orbit-Live-Chat': '1',
            ...(minimumViewerRevision
              ? { 'X-Orbit-Minimum-Revision': minimumViewerRevision }
              : {}),
          },
        ),
      )
    },
    async settings(context) {
      return decodeResponse<BoundSettings>(
        'GameSettings',
        await request(
          `${universeApi(context.binding.universe)}/settings`,
          'POST',
          context,
          csrf,
          10000,
          { 'X-Orbit-Debris-Settings': '1' },
        ),
      )
    },
    async quote(context, requestBody) {
      return decodeResponse<BoundQuote>(
        'GameQuote',
        await request(
          `${universeApi(context.binding.universe)}/quotes`,
          'POST',
          { context, request: requestBody },
          csrf,
        ),
      )
    },
    async submit(envelope) {
      return decodeResponse<BoundReceipt>(
        'GameReceipt',
        await request(
          `${universeApi(envelope.binding.universe)}/${envelope.protocol === 4 && !envelope.presence ? 'presence' : 'commands'}`,
          'POST',
          envelope.protocol === 4
            ? envelope.presence
              ? {
                  presence: envelope.presence,
                  gameplay: {
                    protocol: 4,
                    binding: envelope.binding,
                    command_id: envelope.command_id,
                    command: envelope.command,
                  },
                }
              : {
                  protocol: 4,
                  binding: envelope.binding,
                  command_id: envelope.command_id,
                  command: envelope.command,
                }
            : envelope,
          csrf,
        ),
      )
    },
    async receipt(b, id) {
      return decodeResponse<BoundReceipt>(
        'GameReceipt',
        await request(
          `${universeApi(b.universe)}/commands/${id}?epoch=${b.epoch}`,
        ),
      )
    },
  }
}
