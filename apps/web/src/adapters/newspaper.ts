import { commandId } from './command-id'
import { universeApi } from './api-path'
import { readJsonResponse, request } from './http'
import { ContractDataError, decodeResponse } from '../client-model/schema'
import type { components } from '../contracts'
import type { Binding } from '../client-model/commands'
import type {
  Action,
  Clipping,
  Desk,
  Edition,
  EditionPage,
  PressQuery,
} from '../features/newspaper/model'

const mentionHeaders = { 'X-Orbit-Press-Mentions': '1' }
const publicBase = (universe: string) =>
  '/v1/public/universes/' + encodeURIComponent(universe) + '/newspaper'
// Compare the publication timestamp with the serving clock. A reader's device may be on the wrong date.
async function readDatedPage(path: string) {
  const response = await fetch(path, {
    credentials: 'same-origin',
    cache: 'no-store',
    signal: AbortSignal.timeout(10000),
  })
  return {
    body: await readJsonResponse(response),
    servedAt: Date.parse(response.headers.get('Date') ?? ''),
  }
}
export async function listEditions(
  universe: string,
  before?: number,
  limit = 20,
) {
  const query = new URLSearchParams({ limit: String(limit) })
  if (before) query.set('before', String(before))
  const { body, servedAt } = await readDatedPage(
    publicBase(universe) + '/editions?' + query,
  )
  const page = decodeResponse<EditionPage>('EditionPage', body)
  return {
    ...page,
    editions: page.editions.map((issue) => ({ ...issue, servedAt })),
  }
}
export async function readEdition(universe: string, id: string) {
  const { body, servedAt } = await readDatedPage(
    publicBase(universe) + '/editions/' + encodeURIComponent(id),
  )
  return { ...decodeResponse<Edition>('PrintedEdition', body), servedAt }
}
export async function listAuthors(universe: string, before?: string) {
  const params = new URLSearchParams({ limit: '24' })
  if (before) params.set('before', before)
  const value = await request(publicBase(universe) + '/authors?' + params)
  return decodeResponse<components['schemas']['AuthorDirectory']>(
    'AuthorDirectory',
    value,
  )
}
export async function readAuthor(
  universe: string,
  author: string,
  before?: string,
) {
  const params = new URLSearchParams({ limit: '24' })
  if (before) params.set('before', before)
  const value = await request(
    publicBase(universe) +
      '/authors/' +
      encodeURIComponent(author) +
      '?' +
      params,
  )
  return decodeResponse<components['schemas']['AuthorProfile']>(
    'AuthorProfile',
    value,
  )
}
export async function listSectionArticles(
  universe: string,
  section: string,
  before?: string,
) {
  const params = new URLSearchParams({ section, limit: '20' })
  if (before) params.set('before', before)
  const value = await request(
    publicBase(universe) + '/sections/articles?' + params,
  )
  return decodeResponse<components['schemas']['SectionArticlePage']>(
    'SectionArticlePage',
    value,
  )
}
// In-game readers receive their scoped mentions with article feedback.
export function readClipping(
  universe: string,
  id: string,
  options?: { publicMentions: boolean },
) {
  return request(
    publicBase(universe) + '/clippings/' + encodeURIComponent(id),
    'GET',
    undefined,
    undefined,
    10000,
    options?.publicMentions ? mentionHeaders : undefined,
  ).then((value) => decodeResponse<Clipping>('Clipping', value))
}
export function readCorrections(universe: string, clipping: string) {
  return request(
    publicBase(universe) +
      '/clippings/' +
      encodeURIComponent(clipping) +
      '/corrections',
  ).then((value) => {
    if (!Array.isArray(value))
      throw new ContractDataError('Clipping corrections')
    return value.map((row) =>
      decodeResponse<components['schemas']['ClippingCorrection']>(
        'ClippingCorrection',
        row,
      ),
    )
  })
}
export function newspaperApi(binding: Binding, csrf: string) {
  const path = universeApi(binding.universe) + '/newspaper'
  const context = () => ({ binding, request_id: commandId(crypto) })
  return {
    query: (query: PressQuery) =>
      request(
        path + '/query',
        'POST',
        { context: context(), query },
        csrf,
        10000,
        mentionHeaders,
      ).then((value) => decodeResponse<Desk>('PressView', value)),
    command: (action: Action, id: string) =>
      request(
        path + '/commands',
        'POST',
        { context: context(), command_id: id, action },
        csrf,
      ).then((value) =>
        decodeResponse<components['schemas']['PressReceipt']>(
          'PressReceipt',
          value,
        ),
      ),
  }
}
