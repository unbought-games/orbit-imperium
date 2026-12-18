import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import { expect, it } from 'vitest'
import missileDefenses from '../../../../contracts/fixtures/espionage-missile-defenses.json'
import { expandedEspionage } from '../test-support/espionage-observation'
import { ReportObservation } from './report-observation'
import { PlayerProfilesContext } from '../shell/player-profiles-context'
import { PlayerProfilesController } from '../client-model/player-profiles'

const profiles = new PlayerProfilesController(async () => {
  throw Error('No network in static rendering')
})

const render = (payload: Record<string, unknown>) =>
  renderToStaticMarkup(
    createElement(
      PlayerProfilesContext.Provider,
      { value: profiles },
      createElement(ReportObservation, { payload }),
    ),
  ).replace(/<[^>]+>/g, '')

it('presents a moon creation notice with its recorded diameter and coordinates', () => {
  const text = render({
    kind: 'MoonCreated',
    coordinates: { galaxy: 1, system: 371, position: 12 },
    diameter_km: 8366,
    body: 'private-moon-id',
    parent: 'private-parent-id',
  })
  expect(text).toContain('Moon created')
  expect(text).toContain('[1:371:12]')
  expect(text).toContain('8,366 km diameter · 1 field')
  expect(text).toContain('debris remains available to recycle')
  expect(text).not.toContain('private-')
})

it('shows both stored missile quantities inside revealed defenses only', () => {
  const text = render({ kind: 'Espionage', defenses: missileDefenses })
  expect(text).toContain(
    'DefensesRocket Launcher100Anti Ballistic Missile6Interplanetary Missile4',
  )
  const hidden = render({
    kind: 'Espionage',
    defenses: {
      visibility: 'Unknown',
      value: missileDefenses.value,
    },
  })
  expect(hidden).not.toContain('Missile')
  expect(hidden).toContain('Unknown')
})

it('distinguishes observed zero resources, an empty fleet and unrevealed defenses', () => {
  const text = render({
    kind: 'Espionage',
    resources: {
      visibility: 'Known',
      value: { metal: '0', crystal: '120000000', deuterium: '0' },
    },
    fleet: { visibility: 'Known', value: [] },
    defenses: { visibility: 'Unknown' },
  })
  expect(text).toContain('Resources01200Stationed ships')
  expect(text).toContain('No stationed ships')
  expect(text).toContain(
    'No stationed shipsUnknownThe target may still be defended.DefensesBuildingsResearch',
  )
  expect(text).not.toContain('No defenses')
})

it('groups only missing categories once, after the findings and before contact details', () => {
  const unknown = { visibility: 'Unknown' }
  const limited = render({
    ...expandedEspionage,
    fleet: unknown,
    defenses: unknown,
    buildings: unknown,
    research: unknown,
  })
  expect(limited).toContain(
    'Resources18,76310,441560UnknownThe target may still be defended.ShipsDefensesBuildingsResearchActivity before contact',
  )
  expect(limited.match(/Unknown/g)).toHaveLength(1)
  expect(limited).not.toMatch(
    /No stationed ships|No defenses|No buildings|No research/,
  )
  const research = render({ ...expandedEspionage, research: unknown })
  expect(research).toContain('UnknownResearchActivity before contact')
  expect(research).not.toContain('may still be defended')
  expect(research).toContain('No defenses')
  expect(render(expandedEspionage)).not.toContain('Unknown')
})

it('flags unreadable sections and keeps valid quantities from partially readable scans', () => {
  const fleet = {
    visibility: 'Known',
    value: [{ item: { id: 'Cruiser' }, count: 'invalid' }],
  }
  const resources = {
    visibility: 'Known',
    value: { metal: null, crystal: 'invalid' },
  }
  const empty = render({ kind: 'Espionage', fleet, resources })
  expect(empty).toContain(
    'UnknownThe target may still be defended.ResourcesShipsDefensesBuildingsResearch',
  )
  expect(empty).not.toMatch(/No stationed ships|Cruiser/)
  const partial = render({
    kind: 'Espionage',
    fleet: {
      ...fleet,
      value: [...fleet.value, { item: { id: 'SmallCargo' }, count: '0' }],
    },
    resources: {
      ...resources,
      value: { ...resources.value, deuterium: '1000000' },
    },
  })
  expect(partial).toContain('Resources1Stationed shipsSmall Cargo0')
  expect(partial).not.toContain('Cruiser')
})

it('floors combat points and resource observations while preserving unknown data', () => {
  const text = render({
    kind: 'Combat',
    outcome: 'Draw',
    mission: 'Attack',
    debris: {
      metal: '1999999',
      crystal: '9007199254740993123456',
      deuterium: 'invalid',
    },
    rounds: [
      {
        number: 1,
        shots: 2,
        raw_attack_ticks: '199999',
        shield_removed_ticks: '99999',
        hull_removed_ticks: 'invalid',
        explosions: 0,
      },
    ],
  })
  expect(text).toContain('metal1crystal9,007,199,254,740,993deuteriumUnknown')
  expect(text).toContain(
    'Attack power1Shield damage dealt0Hull damage dealtUnknown',
  )
  expect(text).not.toMatch(/\d\.\d/)
})
it.each([
  ['Moon', 'Planet', 'from the moon at [1:19:6] to your planet at [1:1:7]'],
  ['Planet', 'Moon', 'from the planet at [1:19:6] to your moon at [1:1:7]'],
  [
    undefined,
    undefined,
    'from the planet at [1:19:6] to your planet at [1:1:7]',
  ],
  [null, 'Moon', 'from [1:19:6] to your moon at [1:1:7]'],
])(
  'identifies spy contact endpoints for %s to %s',
  (origin_kind, target_kind, expected) => {
    expect(
      render({
        kind: 'SpyContact',
        origin_kind,
        target_kind,
        origin: { galaxy: 1, system: 19, position: 6 },
        target: { galaxy: 1, system: 1, position: 7 },
      }),
    ).toContain(expected)
  },
)

it('keeps exact integer probability context alongside floored percentages', () => {
  expect(
    render({ kind: 'SpyContact', probability_ppm: 53584, detected: false }),
  ).toContain('Counterespionage: 5% (53584 parts per million)')
})

it('renders only observed building levels under their subsection headings', () => {
  const text = render({
    kind: 'Espionage',
    buildings: {
      visibility: 'Known',
      value: { ResearchLab: 2, MetalMine: null, LegacyBuilding: 0 },
    },
  })
  expect(text).toContain(
    'BuildingsInfrastructureResearch LabLevel 2Other buildingsLegacy BuildingLevel 0',
  )
  expect(text).not.toContain('Crystal Mine')
  expect(text).not.toContain('Observed level')
})

it('keeps hidden buildings distinct from an observed empty section', () => {
  const hidden = render({
    kind: 'Espionage',
    buildings: { visibility: 'Unknown', value: { MetalMine: 30 } },
  })
  expect(hidden).toContain('BuildingsResearch')
  expect(hidden).not.toContain('Mines')
  expect(hidden).not.toContain('Metal Mine')
  expect(
    render({
      kind: 'Espionage',
      buildings: { visibility: 'Known', value: {} },
    }),
  ).toContain('BuildingsNo buildings')
})

it('flags buildings as unknown when every returned level is missing', () => {
  const text = render({
    kind: 'Espionage',
    buildings: { visibility: 'Known', value: { ResearchLab: null } },
  })
  expect(text).toContain('BuildingsResearch')
  expect(text).not.toContain('Research Lab')
})
it('renders observed research in report groups without inventing missing levels', () => {
  const text = render({
    kind: 'Espionage',
    research: {
      visibility: 'Known',
      value: {
        ComputerTechnology: 2,
        CombustionDrive: 3,
        EnergyTechnology: null,
        EspionageTechnology: 0,
        WeaponsTechnology: 4,
        FutureResearch: 1,
      },
    },
  })
  expect(text).toContain(
    'ResearchCombat and espionageWeapons TechnologyLevel 4Espionage TechnologyLevel 0Drive researchCombustion DriveLevel 3Advanced researchComputer TechnologyLevel 2Other researchFuture ResearchLevel 1',
  )
  expect(text).not.toContain('Shielding Technology')
  expect(text).not.toContain('Observed level')
})

it.each([
  undefined,
  { visibility: 'Unknown', value: { WeaponsTechnology: 30 } },
  { visibility: 'Unavailable', value: { WeaponsTechnology: 30 } },
])(
  'never renders research groups for unrevealed intelligence (%j)',
  (research) => {
    const text = render({ kind: 'Espionage', research })
    expect(text).toContain('BuildingsResearch')
    expect(text).not.toContain('Combat and espionage')
    expect(text).not.toContain('Weapons Technology')
    expect(text).not.toContain('No research')
  },
)

it('leads a contact-lost report with the known fleet loss without inventing the defender result', () => {
  const text = render({
    kind: 'ContactLost',
    target: { galaxy: 1, system: 1, position: 1 },
    own_lost_ships: [{ ship_type: 'LightFighter', count: '1000' }],
    own_cargo_loss: { metal: '0', crystal: '0', deuterium: '0' },
  })
  expect(text).toContain('Your fleet was destroyed')
  expect(text).toContain('The defender’s outcome is unknown.')
  expect(text).toContain('Light Fighter1,000')
  expect(text).not.toContain('Defender victory')
  expect(text).not.toContain('How the battle unfolded')
})

it('uses public names consistently across combat rounds and espionage with safe fallback', () => {
  const owner = '9516d363-0000-4000-8000-000000000001'
  const unknown = 'afcb76c1-0000-4000-8000-000000000002'
  const playerNames = { [owner]: 'Vega <Commander>' }
  const origin = { owner, side: 'Attacker', units: [] }
  const markup = renderToStaticMarkup(
    createElement(ReportObservation, {
      playerNames,
      payload: {
        kind: 'Combat',
        participants: [origin, { owner: unknown, side: 'Defender' }],
        survivors: [origin],
        gross_losses: [origin],
        recovered: [origin],
        permanent_losses: [origin],
        rounds: [{ start: [origin], end: [origin] }],
      },
    }),
  )
  expect(
    markup
      .match(/<h3>.*?<\/h3>/g)
      ?.map((heading) => heading.replace(/<[^>]+>/g, '')),
  ).toContain('Vega &lt;Commander&gt;')
  expect(
    markup
      .match(/<h4>.*?<\/h4>/g)
      ?.map((heading) => heading.replace(/<[^>]+>/g, '')),
  ).toContain('Attacker · Vega &lt;Commander&gt;')
  expect(markup).toContain('Player afcb76c1')
  expect(markup).not.toContain('Player 9516d363')
  for (const payload of [
    { kind: 'Espionage', target: { owner } },
    { kind: 'SpyContact', sender: owner },
  ]) {
    expect(
      renderToStaticMarkup(
        createElement(ReportObservation, { payload, playerNames }),
      ),
    ).toContain('Vega &lt;Commander&gt;')
  }
})

it('places historical target identity first and activity and detection after all intelligence', () => {
  const markup = renderToStaticMarkup(
    createElement(ReportObservation, {
      playerNames: { player: 'Commander Vega' },
      targetActions: createElement('button', null, 'Attack'),
      payload: {
        kind: 'Espionage',
        target: {
          body: 'target',
          owner: 'player',
          kind: 'Planet',
          name: 'Nova Roma',
          coordinates: { galaxy: 1, system: 1, position: 11 },
        },
        resources: {
          visibility: 'Known',
          value: {
            metal: '18763000000',
            crystal: '10441000000',
            deuterium: '560000000',
          },
        },
        activity: { type: 'Minutes', minutes: 20 },
        counterespionage: { probability_ppm: 0, detected: false },
      },
    }),
  )
  const text = markup.replace(/<[^>]+>/g, '')
  expect(text).toContain('Commander Vega')
  expect(text).toContain('Nova Roma · [1:1:11]')
  expect(markup).toContain('/planet-11-96.webp')
  expect(text.indexOf('Attack')).toBeLessThan(text.indexOf('Resources'))
  expect(text.indexOf('Research')).toBeLessThan(
    text.indexOf('Activity before contact: 20 minutes'),
  )
  expect(text.indexOf('Research')).toBeLessThan(
    text.indexOf('Counterespionage: 0%'),
  )
  expect(text).toContain('Activity before contact: 20 minutes.Counterespionage')
  expect(text).not.toContain('Fleet contact may cause activity')
  expect(markup.match(/<svg[^>]+data-resource=/g)).toHaveLength(3)
  expect(text).toContain('18,76310,441560')
})

it.each(['Delivered', 'Returned', 'Deployed', 'Colonized', 'ContactLost'])(
  'uses resource symbols in %s report details',
  (kind) => {
    const resources = {
      metal: '1000000',
      crystal: '2000000',
      deuterium: '3000000',
    }
    const markup = renderToStaticMarkup(
      createElement(ReportObservation, {
        payload: {
          kind,
          cargo: resources,
          resources,
          own_cargo_loss: resources,
        },
      }),
    )
    for (const resource of ['metal', 'crystal', 'deuterium']) {
      expect(markup).toContain(`data-resource="${resource}"`)
      expect(markup).toContain(`color:var(--resource-${resource})`)
    }
  },
)

it.each([
  [
    'fleet',
    [],
    'No stationed ships',
    'UnknownThe target may still be defended.Ships',
  ],
  [
    'defenses',
    [],
    'No defenses',
    'UnknownThe target may still be defended.Defenses',
  ],
  ['buildings', {}, 'No buildings', 'UnknownBuildings'],
  ['research', {}, 'No research', 'UnknownResearch'],
])(
  'describes an empty %s section plainly without confusing it with unrevealed intelligence',
  (section, value, message, warning) => {
    const revealed = render({
      ...expandedEspionage,
      [section as string]: { visibility: 'Known', value },
    })
    expect(revealed).toContain(message)
    expect(revealed).not.toContain('Known empty')
    expect(revealed).not.toContain('Unknown')
    const hidden = render({
      ...expandedEspionage,
      [section as string]: { visibility: 'Unknown' },
    })
    expect(hidden).not.toContain(message)
    expect(hidden).toContain(warning)
  },
)

const targetCoordinates = { galaxy: 2, system: 3, position: 4 }
it.each(['Combat', 'Espionage'])(
  'renders %s historical body identity with shared fallbacks',
  (kind) => {
    for (const [name, bodyKind, expected] of [
      ['Nova Roma', 'Planet', 'Nova Roma'],
      ['Luna', 'Moon', 'Luna (Moon)'],
      [null, 'Planet', 'Planet'],
      ['   ', 'Moon', 'Moon'],
      [42, 'Planet', 'Planet'],
      [
        '<script>alert(1)</script>',
        'Planet',
        '&lt;script&gt;alert(1)&lt;/script&gt;',
      ],
    ]) {
      const identity =
        kind === 'Combat'
          ? {
              target: targetCoordinates,
              target_name: name,
              target_kind: bodyKind,
            }
          : { target: { coordinates: targetCoordinates, name, kind: bodyKind } }
      expect(render({ kind, ...identity })).toContain(`${expected} · [2:3:4]`)
    }
  },
)
it('keeps legacy combat coordinates and never borrows identity for contact-lost reports', () => {
  expect(render({ kind: 'Combat', target: targetCoordinates })).toContain(
    'Combat report · [2:3:4]',
  )
  expect(render({ kind: 'Combat', target_name: 'Nova Roma' })).toContain(
    'Nova Roma · Unavailable',
  )
  const restricted = render({
    kind: 'ContactLost',
    target: targetCoordinates,
    target_name: 'Hidden',
    target_kind: 'Moon',
  })
  expect(restricted).toContain('Combat report · Moon · [2:3:4]')
  expect(restricted).not.toContain('Hidden')
  expect(render({ kind: 'ContactLost', target: targetCoordinates })).toContain(
    'Combat report · [2:3:4]',
  )
})

it('shows newly collected resources and preserves explicit zero harvests', () => {
  for (const metal of ['250000000', '0']) {
    const text = render({
      kind: 'Harvested',
      harvested: { metal, crystal: '0', deuterium: '0' },
      cargo: {
        metal: '10713000000',
        crystal: '8238000000',
        deuterium: '2608000000',
      },
    })
    expect(text).toContain(`Harvested resources${metal === '0' ? '0' : '250'}0`)
    expect(text).not.toContain('Carried resources')
    expect(text).not.toContain('unavailable')
    expect(text).not.toContain('2,608')
  }
})

it('labels historical harvest cargo honestly without inventing a collection amount', () => {
  const text = render({
    kind: 'Harvested',
    cargo: {
      metal: '10713000000',
      crystal: '8238000000',
      deuterium: '2608000000',
    },
  })
  expect(text).toContain('Harvested amount unavailable')
  expect(text).toContain('including cargo loaded before departure')
  expect(text).toContain('Carried resources10,7138,2382,608')
})

it('uses the recorded body kind to keep moon structures out of planet reports', () => {
  const observation = {
    kind: 'Espionage',
    buildings: {
      visibility: 'Known',
      value: {
        RoboticsFactory: 2,
        LunarBase: 0,
        SensorPhalanx: 0,
        JumpGate: 0,
      },
    },
  }
  const planet = render({ ...observation, target: { kind: 'Planet' } })
  expect(planet).toContain('Robotics FactoryLevel 2')
  for (const name of ['Lunar Base', 'Sensor Phalanx', 'Jump Gate']) {
    expect(planet).not.toContain(name)
    expect(render({ ...observation, target: { kind: 'Moon' } })).toContain(name)
  }
})

it('pairs expanded planet levels with their recorded groups in publication order', () => {
  const text = renderToStaticMarkup(
    createElement(ReportObservation, {
      payload: expandedEspionage,
      shared: true,
    }),
  ).replace(/<[^>]+>/g, '')
  expect(text).toContain(
    [
      'BuildingsMinesMetal MineLevel 7Crystal MineLevel 6Deuterium SynthesizerLevel 0',
      'PowerSolar PlantLevel 9Fusion ReactorLevel 3',
      'StorageMetal StorageLevel 0Crystal StorageLevel 0Deuterium TankLevel 0',
      'ProductionRobotics FactoryLevel 0Nanite FactoryLevel 1',
      'InfrastructureShipyardLevel 0Research LabLevel 2',
    ].join(''),
  )
  expect(text).toContain(
    [
      'ResearchCombat and espionageWeapons TechnologyLevel 8Shielding TechnologyLevel 0Armour TechnologyLevel 0Espionage TechnologyLevel 5',
      'Drive researchCombustion DriveLevel 0Impulse DriveLevel 0Hyperspace DriveLevel 0',
      'Basic researchEnergy TechnologyLevel 0Plasma TechnologyLevel 2',
      'Advanced researchComputer TechnologyLevel 0AstrophysicsLevel 0',
    ].join(''),
  )
  expect(text).not.toContain('Unknown')
  expect(text).not.toMatch(/Observed level|Lunar Base|Sensor Phalanx|Jump Gate/)
})
