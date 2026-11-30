import { commandId } from './command-id'
import { universeApi } from './api-path'
import { request } from './http'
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

const publicBase = (universe: string) =>
  '/v1/public/universes/' + encodeURIComponent(universe) + '/newspaper'
export function listEditions(universe: string, before?: number, limit = 20) {
  const query = new URLSearchParams({ limit: String(limit) })
  if (before) query.set('before', String(before))
  return request(publicBase(universe) + '/editions?' + query).then((value) =>
    decodeResponse<EditionPage>('EditionPage', value),
  )
}
export function readEdition(universe: string, id: string) {
  return request(
    publicBase(universe) + '/editions/' + encodeURIComponent(id),
  ).then((value) => decodeResponse<Edition>('PrintedEdition', value))
}
export function readClipping(universe: string, id: string) {
  return request(
    publicBase(universe) + '/clippings/' + encodeURIComponent(id),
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
