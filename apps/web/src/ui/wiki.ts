import type { components } from '../contracts'

import fieldNotes from '../../../../rules/reference/catalog-field-notes.json'

const sections = {
  Building: 'buildings',
  Research: 'research',
  Ship: 'ships',
  Defense: 'defenses',
  Missile: 'missiles',
}

export function catalogPath({
  kind,
  id,
}: components['schemas']['CatalogKey3']) {
  if (!Object.hasOwn(fieldNotes, id)) return undefined
  const slug = id.replace(/([a-z])([A-Z])/g, '$1-$2').toLowerCase()
  return `/wiki/${sections[kind]}/${slug}/`
}
