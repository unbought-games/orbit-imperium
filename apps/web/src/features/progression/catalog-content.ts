import fieldNotes from '../../../../../rules/reference/catalog-field-notes.json'
import { shipGroup } from '../ship-order'
import { resolveCatalogArt } from '../../ui/artwork'
import type { components } from '../../contracts'
import type { CatalogArt } from '../../ui/image-catalog'
import { resourceBuildings } from './resource-buildings'
type Key = components['schemas']['CatalogKey3']
export type CatalogContent = {
  id: string
  art: CatalogArt
  description: string
}
const content: Readonly<Record<string, string>> = fieldNotes
export function catalogContent(key: Key): CatalogContent {
  const resource =
    key.kind === 'Building'
      ? resourceBuildings.find((x) => x.id === key.id)
      : undefined
  if (resource) return resource
  const entry = content[key.id]
  return {
    id: key.id,
    art: resolveCatalogArt(key),
    description:
      entry ??
      'This technology is part of the universe catalog. Availability and prerequisites are determined by this universe’s ruleset.',
  }
}
export const facilityIds = [
  'RoboticsFactory',
  'Shipyard',
  'ResearchLab',
  'NaniteFactory',
  'Terraformer',
  'MissileSilo',
  'AllianceDepot',
  'LunarBase',
  'SensorPhalanx',
  'JumpGate',
]
export function catalogGroup(key: Key) {
  if (key.kind === 'Building') return 'Facility buildings'
  if (key.kind === 'Missile') return 'Missile warfare'
  if (key.kind === 'Defense') return 'Defensive structures'
  if (key.kind === 'Ship')
    return shipGroup({ key }) === 'Civil' ? 'Civil ships' : 'Combat ships'
  if (key.kind === 'Research') {
    if (key.id.endsWith('Drive')) return 'Drive research'
    if (
      ['WeaponsTechnology', 'ShieldingTechnology', 'ArmourTechnology'].includes(
        key.id,
      )
    )
      return 'Combat research'
    if (
      [
        'ComputerTechnology',
        'EspionageTechnology',
        'Astrophysics',
        'IntergalacticResearchNetwork',
        'GravitonTechnology',
      ].includes(key.id)
    )
      return 'Advanced research'
    return 'Basic research'
  }
  return 'Other technology'
}
