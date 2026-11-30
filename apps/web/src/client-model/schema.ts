import Ajv from 'ajv/dist/2020.js'
import { completeProduction, gameViewFromContract } from './game-view-contract'
import { knownResponseFields } from './response-fields'
import addFormats from 'ajv-formats'
import schema from '../../../../contracts/openapi.json' with { type: 'json' }
import { ContractDataError } from './contract-error'
export {
  ContractDataError,
  incompatibleResponseMessage,
} from './contract-error'
const ajv = new Ajv({ strict: false })
addFormats(ajv)
ajv.addSchema({ components: schema.components }, 'orbit')

function matches(pointer: string, value: unknown) {
  const validator = ajv.getSchema('orbit' + pointer)
  if (!validator) throw new ContractDataError(pointer)
  return validator(value) === true
}

function checkedGameData<T>(name: string, value: unknown): T {
  const view = gameViewFromContract(name, value)
  if (view && !completeProduction(view)) throw new ContractDataError(name)
  return value as T
}

/** Strict validation for requests, stored commands and internal game state. */
export function validate<T>(name: string, value: unknown): T {
  if (!matches('#/components/schemas/' + name, value))
    throw new ContractDataError(name)
  return checkedGameData<T>(name, value)
}

/** Decode server data into the fields understood by this build. */
export function decodeResponse<T>(name: string, value: unknown): T {
  const pointer = '#/components/schemas/' + name
  if (matches(pointer, value)) return checkedGameData<T>(name, value)
  const projected = knownResponseFields(
    schema.components.schemas,
    name,
    value,
    matches,
  )
  return validate<T>(name, projected)
}
