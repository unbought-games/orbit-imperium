import { request } from '../../adapters/http'
import { commandId } from '../../adapters/command-id'
import { universeApi } from '../../adapters/api-path'
import type { Binding } from '../../client-model/commands'
import { ContractDataError } from '../../client-model/contract-error'

export type OpeningOperation = 'status' | 'discover'

export async function openingRequest(
  binding: Binding,
  csrf: string,
  operation: OpeningOperation,
) {
  const response = await request(
    `${universeApi(binding.universe)}/opening/${operation}`,
    'POST',
    { binding, request_id: commandId(crypto) },
    csrf,
  )
  if (
    !response ||
    typeof response !== 'object' ||
    !('beat' in response) ||
    (response.beat !== null &&
      response.beat !== 'signal' &&
      response.beat !== 'vigil' &&
      response.beat !== 'salvage') ||
    !('discovery' in response) ||
    (response.discovery !== null &&
      (typeof response.discovery !== 'object' ||
        !('source_id' in response.discovery) ||
        typeof response.discovery.source_id !== 'string'))
  )
    throw new ContractDataError('S001OpeningStatus')
  return {
    beat: response.beat,
    open: response.beat !== null,
    observed: response.discovery !== null,
  }
}

export async function readSignalBeat(binding: Binding, csrf: string) {
  return (await openingRequest(binding, csrf, 'status')).beat === 'signal'
}
