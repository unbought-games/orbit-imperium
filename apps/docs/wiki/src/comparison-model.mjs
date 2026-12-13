export const comparisons = {
  ships: {
    title: 'Compare ships',
    aliases: ['ship comparison', 'fleet comparison'],
    defaults: ['Battlecruiser', 'Battleship', 'Destroyer'],
  },
  defenses: {
    title: 'Compare defenses',
    aliases: ['defense comparison', 'compare defences'],
    defaults: ['RocketLauncher', 'LightLaser', 'HeavyLaser'],
  },
}

const combat = ['WeaponsTechnology', 'ShieldingTechnology', 'ArmourTechnology']
export const technologies = (section) =>
  section === 'ships'
    ? [
        ...combat,
        'CombustionDrive',
        'ImpulseDrive',
        'HyperspaceDrive',
        'HyperspaceTechnology',
      ]
    : combat

// Make the unit you came from the first column, even on narrow screens.
export function startingUnits(section, id) {
  const defaults = comparisons[section].defaults
  if (!id) return defaults
  const peers = {
    Recycler: ['LargeCargo', 'SmallCargo'],
    ColonyShip: ['LargeCargo'],
    SolarSatellite: ['EspionageProbe'],
    EspionageProbe: ['SolarSatellite'],
    Dreadnought: ['Destroyer', 'Bomber'],
    LargeCargo: ['SmallCargo'],
    SmallCargo: ['LargeCargo'],
    HeavyFighter: ['LightFighter', 'Cruiser'],
    LightFighter: ['HeavyFighter', 'Cruiser'],
    Cruiser: ['LightFighter', 'Battlecruiser'],
    Bomber: ['Destroyer', 'Dreadnought'],
    SmallShieldDome: ['LargeShieldDome'],
    LargeShieldDome: ['SmallShieldDome'],
    GaussCannon: ['IonCannon', 'PlasmaTurret'],
    IonCannon: ['GaussCannon', 'PlasmaTurret'],
    PlasmaTurret: ['GaussCannon', 'IonCannon'],
  }
  return [...new Set([id, ...(peers[id] ?? defaults)])].slice(0, 3)
}

export function comparisonHref(section, id) {
  const path = '/wiki/' + section + '/compare/'
  return id ? path + '?units=' + startingUnits(section, id).join(',') : path
}

export function readPlan(section, allowed, query) {
  const params = new URLSearchParams(query)
  const selected = [
    ...new Set(
      (params.get('units') ?? '')
        .split(',')
        .filter((id) => allowed.includes(id)),
    ),
  ]
  /** @type {Record<string,number>} */
  const levels = {}
  for (const tech of technologies(section)) {
    const raw = params.get(tech)
    if (
      raw &&
      /^\d+$/.test(raw) &&
      Number(raw) > 0 &&
      Number(raw) <= 4294967295
    )
      levels[tech] = Number(raw)
  }
  return {
    ids:
      selected.length || params.get('units') === ''
        ? selected
        : startingUnits(section),
    levels,
  }
}

// Align each opponent once across columns. A missing matchup has no extra shot.
export function matchups(series) {
  const rows = new Map()
  for (const [column, values] of series.entries()) {
    for (const { unit, factor } of values ?? []) {
      if (!rows.has(unit.id))
        rows.set(unit.id, { unit, factors: Array(series.length).fill(null) })
      rows.get(unit.id).factors[column] = factor
    }
  }
  return [...rows.values()].sort(
    (a, b) =>
      Math.max(...b.factors) - Math.max(...a.factors) ||
      a.unit.id.localeCompare(b.unit.id),
  )
}

export function chance(factor) {
  return (
    (100 * (1 - 1 / Number(factor))).toLocaleString('en-US', {
      maximumFractionDigits: 2,
    }) + '%'
  )
}
