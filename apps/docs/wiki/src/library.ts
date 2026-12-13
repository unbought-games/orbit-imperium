import { getCollection } from 'astro:content'
import snapshot from '../catalog.json'
import notes from '../../../../rules/reference/catalog-field-notes.json'
import {
  resolveCatalogArt,
  resolvePlanetArt,
} from '../../../web/src/ui/artwork'
import { label } from '../../../web/src/ui/format'
import { shipGroup } from '../../../web/src/features/ship-order'
import { catalogPath } from '../../../web/src/ui/wiki'

const groups = {
  buildings: 'Buildings',
  research: 'Research',
  ships: 'Ships',
  defenses: 'Defenses',
  missiles: 'Missiles',
}
export const categories = {
  'getting-started': 'Getting started',
  guides: 'Strategy guides',
  mechanics: 'Game mechanics',
  universe: 'Universe',
  resources: 'Resources',
  ...groups,
}
export const path = (id: string) => '/wiki/' + (id ? id + '/' : '')
export const catalog = snapshot.map(({ entry, base }) => {
  const { id, kind } = entry.key
  const key = entry.key as Parameters<typeof resolveCatalogArt>[0]
  const url = catalogPath(key)
  if (!url) throw Error('Missing field notes for ' + id)
  return {
    entry,
    base,
    id,
    url,
    title: label(id),
    section: url.split('/')[2],
    art: resolveCatalogArt(key),
    summary: notes[id as keyof typeof notes],
    group: kind === 'Ship' ? shipGroup({ key }) + ' ships' : null,
  }
})
export function item(id: string) {
  const match = catalog.find((e) => e.id === id)
  if (!match) throw new Error('Unknown wiki catalog key ' + id)
  return match
}
export function artwork(id: string) {
  if (id === 'Moon')
    return {
      src: '/art/atlas/moon-01-640.webp',
      thumbnail: '/art/atlas/moon-01-96.webp',
    }
  if (id.startsWith('Planet')) return resolvePlanetArt(Number(id.slice(6)))
  return item(id).art
}
export async function library() {
  const entries = await getCollection('articles')
  const articles = entries
    .map((doc) => ({
      ...doc.data,
      doc,
      url: path(doc.id),
      section: doc.id.split('/')[0],
      art: doc.data.art ? artwork(doc.data.art) : null,
    }))
    .sort((a, b) => a.order - b.order || a.title.localeCompare(b.title))
  const pages = catalog.map((c) => ({
    ...c,
    doc: entries.find((d) => path(d.id) === c.url),
  }))
  const all = [
    ...articles.filter((a) => !pages.some((c) => c.url === a.url)),
    ...pages,
  ]
  for (const p of all) {
    if (!(p.section in categories)) throw Error('Unknown category ' + p.url)
    if (!p.summary || !p.art || !p.doc)
      throw Error('Missing wiki content or artwork for ' + p.url)
    if (p.doc.data.title !== p.title)
      throw Error('Mismatched catalog title for ' + p.url)
    if (p.section in groups && !('entry' in p))
      throw Error('Unrecognized catalog article ' + p.url)
  }
  return all
}
