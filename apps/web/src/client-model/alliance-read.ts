import type { components } from '../contracts'
import { HttpError } from '../adapters/http-error'

type S = components['schemas']
export class MissingAllianceResponse extends Error {
  readonly condition: string
  constructor(read: S['AllianceQuery']['type']) {
    super('Alliance data couldn’t be refreshed. Try again.')
    this.condition = `No ${read} response matched the current game session.`
  }
}

export function confirmedAllianceView(
  view: S['AllianceView'] | null,
  read: S['AllianceQuery']['type'],
): S['AllianceView'] {
  if (!view) throw new MissingAllianceResponse(read)
  return view
}

/** A transport or service outage does not invalidate a confirmed public record. */
export function transientAllianceReadCondition(
  error: unknown,
): string | undefined {
  if (error instanceof MissingAllianceResponse) return error.condition
  if (error instanceof HttpError) {
    if (error.status === 408 || error.status === 429 || error.status >= 500)
      return `HTTP ${error.status}`
  } else if (
    error instanceof TypeError ||
    (error instanceof DOMException && error.name === 'TimeoutError')
  ) {
    return error.name
  }
}
