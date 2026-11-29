// Response objects can gain fields while requests and persisted orders remain closed.
// Project each union branch independently, so fields from a later variant survive.
type Shape =
  | boolean
  | {
      [keyword: string]: unknown
      $ref?: string
      properties?: Record<string, Shape | undefined>
      required?: string[]
      additionalProperties?: boolean | Shape
      items?: Shape
      prefixItems?: Shape[]
      oneOf?: Shape[]
      anyOf?: Shape[]
    }

type SchemaMap = Record<string, Shape>

export function knownResponseFields(
  definitions: SchemaMap,
  name: string,
  value: unknown,
  matches: (pointer: string, value: unknown) => boolean,
): unknown {
  function collectVariantKeys(shape: Shape, keys: Set<string>) {
    if (typeof shape === 'boolean') return
    if (shape.$ref)
      return collectVariantKeys(
        definitions[shape.$ref.split('/').at(-1)!],
        keys,
      )
    for (const key of Object.keys(shape.properties ?? {})) keys.add(key)
    for (const branch of shape.oneOf ?? shape.anyOf ?? [])
      collectVariantKeys(branch, keys)
  }

  function project(
    shape: Shape,
    pointer: string,
    input: unknown,
    variantKeys?: Set<string>,
  ): unknown {
    if (
      typeof shape === 'boolean' ||
      input === null ||
      typeof input !== 'object'
    )
      return input
    if (shape.$ref) {
      const name = shape.$ref.split('/').at(-1)!
      return project(definitions[name], shape.$ref, input, variantKeys)
    }
    if (Array.isArray(input) && (shape.prefixItems || shape.items))
      return input.map((item, index) => {
        const entry = shape.prefixItems?.[index] ?? shape.items
        return entry
          ? project(
              entry,
              pointer +
                (shape.prefixItems?.[index]
                  ? '/prefixItems/' + index
                  : '/items'),
              item,
            )
          : item
      })
    const fields = input as Record<string, unknown>
    if (
      !Array.isArray(input) &&
      (shape.properties || typeof shape.additionalProperties === 'object')
    ) {
      const entries: [string, unknown][] = []
      for (const [key, value] of Object.entries(fields)) {
        const known = shape.properties && Object.hasOwn(shape.properties, key)
        const child = known
          ? shape.properties![key]
          : shape.additionalProperties
        if (typeof child === 'object') {
          const path = known ? '/properties/' + key : '/additionalProperties'
          entries.push([key, project(child, pointer + path, value)])
        } else if (known || child !== false || variantKeys?.has(key))
          entries.push([key, value])
      }
      return Object.fromEntries(entries)
    }
    // A value containing two known enum tags (e.g. Player and Npc) is malformed.
    // Only drop keys that are new to every variant at this level.
    if (!shape.oneOf && !shape.anyOf) return input
    const keys = variantKeys ?? new Set<string>()
    if (!variantKeys) collectVariantKeys(shape, keys)
    const union = shape.oneOf ? 'oneOf' : 'anyOf'
    for (const [index, branch] of (shape[union] ?? []).entries()) {
      const resolved =
        typeof branch === 'object' && branch.$ref
          ? definitions[branch.$ref.split('/').at(-1)!]
          : branch
      if (
        typeof resolved === 'object' &&
        resolved.required?.some((key) => !Object.hasOwn(fields, key))
      )
        continue
      const path = pointer + '/' + union + '/' + index
      const candidate = project(branch, path, input, keys)
      if (matches(path, candidate)) return candidate
    }
    return input
  }
  return project(definitions[name], '#/components/schemas/' + name, value)
}
