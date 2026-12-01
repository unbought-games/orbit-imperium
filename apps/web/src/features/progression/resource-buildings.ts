import fieldNotes from '../../../../../rules/reference/catalog-field-notes.json'
import { resolveCatalogArt } from '../../ui/artwork'
export const resourceBuildings = [
  {
    id: 'MetalMine',
    art: resolveCatalogArt({ kind: 'Building', id: 'MetalMine' }),
    description: fieldNotes.MetalMine,
  },
  {
    id: 'CrystalMine',
    art: resolveCatalogArt({ kind: 'Building', id: 'CrystalMine' }),
    description: fieldNotes.CrystalMine,
  },
  {
    id: 'DeuteriumSynthesizer',
    art: resolveCatalogArt({ kind: 'Building', id: 'DeuteriumSynthesizer' }),
    description: fieldNotes.DeuteriumSynthesizer,
  },
  {
    id: 'SolarPlant',
    art: resolveCatalogArt({ kind: 'Building', id: 'SolarPlant' }),
    description: fieldNotes.SolarPlant,
  },
  {
    id: 'FusionReactor',
    art: resolveCatalogArt({ kind: 'Building', id: 'FusionReactor' }),
    description: fieldNotes.FusionReactor,
  },
  {
    id: 'MetalStorage',
    art: resolveCatalogArt({ kind: 'Building', id: 'MetalStorage' }),
    description: fieldNotes.MetalStorage,
  },
  {
    id: 'CrystalStorage',
    art: resolveCatalogArt({ kind: 'Building', id: 'CrystalStorage' }),
    description: fieldNotes.CrystalStorage,
  },
  {
    id: 'DeuteriumTank',
    art: resolveCatalogArt({ kind: 'Building', id: 'DeuteriumTank' }),
    description: fieldNotes.DeuteriumTank,
  },
] as const
export type ResourceBuilding = (typeof resourceBuildings)[number]
