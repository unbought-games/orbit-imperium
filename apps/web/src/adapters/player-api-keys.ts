import type { components } from '../contracts'
import { decodeResponse } from '../client-model/schema'
import { universeApi } from './api-path'
import { request } from './http'

export type PlayerApiKey = components['schemas']['PlayerApiKey']
type Issued = components['schemas']['IssuedPlayerKey']

export function playerKeyApi(universe: string, csrf: string) {
  const collection = universeApi(universe) + '/api-keys'
  const item = (id: string) => collection + '/' + encodeURIComponent(id)
  return {
    async list() {
      return decodeResponse<PlayerApiKey[]>(
        'PlayerApiKeyList',
        await request(collection),
      )
    },
    async create(name: string) {
      return decodeResponse<Issued>(
        'IssuedPlayerKey',
        await request(collection, 'POST', { name }, csrf),
      )
    },
    async rename(id: string, name: string) {
      return decodeResponse<PlayerApiKey>(
        'PlayerApiKey',
        await request(item(id), 'PATCH', { name }, csrf),
      )
    },
    async revoke(id: string) {
      await request(item(id), 'DELETE', undefined, csrf)
    },
  }
}
