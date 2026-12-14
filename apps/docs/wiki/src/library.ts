import achievements from '../../../../rules/content/achievements.json'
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
// Achievements have a dedicated index rather than a generated article directory.
export const directories = { ...categories, achievements: 'Achievements' }
export const covers = {
  ships: 'Cruiser',
  resources: 'CrystalMine',
  buildings: 'Shipyard',
  research: 'HyperspaceDrive',
  defenses: 'LargeShieldDome',
  missiles: 'MissileSilo',
  universe: 'Planet4',
  mechanics: 'Moon',
  achievements: 'GravitonTechnology',
  guides: 'LargeCargo',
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

const themes = {
  'industry-and-power': [
    'Industry and power',
    'SolarPlant',
    'resources/energy',
  ],
  'construction-and-storage': [
    'Construction and storage',
    'RoboticsFactory',
    'mechanics/construction',
  ],
  'research-and-engineering': [
    'Research and engineering',
    'ResearchLab',
    'mechanics/research',
  ],
  'colonies-and-geography': [
    'Colonies and geography',
    'Planet8',
    'mechanics/colonization',
  ],
  'shipyards-and-fleets': [
    'Shipyards and fleets',
    'Shipyard',
    'mechanics/manufacturing',
  ],
  'freight-and-neighbors': [
    'Freight and neighbors',
    'LargeCargo',
    'mechanics/transport',
  ],
  'fleet-logistics-and-fleetsaves': [
    'Fleet logistics and fleet saving',
    'SmallCargo',
    'guides/fleet-saving',
  ],
  'intelligence-and-reconnaissance': [
    'Intelligence and reconnaissance',
    'EspionageProbe',
    'mechanics/espionage',
  ],
  'combat-and-defense': [
    'Combat and defense',
    'Battleship',
    'mechanics/combat',
  ],
  'salvage-moons-and-gates': [
    'Salvage, moons and gates',
    'Moon',
    'universe/moons',
  ],
  'cooperation-and-alliances': [
    'Cooperation and alliances',
    'AllianceDepot',
    'universe/alliances',
  ],
  'decisions-timing-and-callbacks': [
    'Decisions and timing',
    'ComputerTechnology',
    'mechanics/flight-time',
  ],
  'long-careers': ['Long careers', 'Planet10', 'universe/empire'],
}
export const awards = achievements
  .filter((a) => !a.traits.includes('hidden'))
  .map((a) => {
    const [theme, art, read] = themes[a.traits[0] as keyof typeof themes]
    return {
      ...a,
      theme,
      art: artwork(art),
      read,
      url: path('achievements/' + a.id),
    }
  })
