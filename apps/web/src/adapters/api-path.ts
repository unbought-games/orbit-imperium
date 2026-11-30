export function universeApi(universe: string) {
  return `/v1/universes/${encodeURIComponent(universe)}`
}
