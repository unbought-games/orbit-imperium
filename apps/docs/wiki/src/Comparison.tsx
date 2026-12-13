import { useEffect, useRef, useState, type ReactNode } from 'react'
import {
  comparisonStats,
  comparisonFacts,
  type ShipEntry,
  type Research,
} from '../../../web/src/features/progression/ship-comparison-model'
import { formatCombatStat } from '../../../web/src/features/progression/ship-statistics-format'
import { ResourceValue } from '../../../web/src/ui/resource-value'
import { label } from '../../../web/src/ui/format'
import { catalogPath } from '../../../web/src/ui/wiki'
import { resolveCatalogArt } from '../../../web/src/ui/artwork'
import {
  matchups,
  readPlan,
  technologies,
  chance,
} from './comparison-model.mjs'
import styles from './comparison.module.css'

type Props = { units: ShipEntry[]; section: 'ships' | 'defenses' }
type Plan = { ids: string[]; levels: Record<string, number> }
type Column = ReturnType<typeof comparisonStats>

function read(
  section: Props['section'],
  units: ShipEntry[],
  query: string,
): Plan {
  return readPlan(
    section,
    units.map((u) => u.key.id),
    query,
  )
}
const number = (value?: string) =>
  value === undefined ? 'Unavailable' : BigInt(value).toLocaleString('en-US')

function statistics(columns: Column[], ships: boolean, custom: boolean) {
  const rows: { name: string; show: (col: Column) => ReactNode }[] = []
  for (const stat of ['attack', 'shield', 'hull'] as const) {
    rows.push({
      name: stat[0].toUpperCase() + stat.slice(1),
      show: (c) =>
        c[stat] === undefined ? 'Unavailable' : formatCombatStat(c[stat]),
    })
  }
  for (const [i, resource] of (
    ['metal', 'crystal', 'deuterium'] as const
  ).entries()) {
    rows.push({
      name: resource[0].toUpperCase() + resource.slice(1) + ' cost',
      show: (c) => (
        <ResourceValue resource={resource}>{number(c.cost?.[i])}</ResourceValue>
      ),
    })
  }
  if (ships)
    rows.push(
      {
        name: 'Cargo capacity',
        show: (c) => (c.stationary ? 'None' : number(c.cargo)),
      },
      {
        name: custom ? 'Effective speed' : 'Base speed',
        show: (c) => (c.stationary ? 'Stationary' : number(c.speed)),
      },
      {
        name: 'Drive',
        show: (c) =>
          c.stationary ? 'None' : c.drive ? label(c.drive) : 'Unavailable',
      },
      {
        name: 'Fuel per ship',
        show: (c) =>
          c.stationary ? (
            'None'
          ) : (
            <ResourceValue resource="deuterium">{number(c.fuel)}</ResourceValue>
          ),
      },
    )
  return rows.map((row) => (
    <tr key={row.name}>
      <th scope="row">{row.name}</th>
      {columns.map((c, i) => (
        <td key={i}>{row.show(c)}</td>
      ))}
    </tr>
  ))
}

function RapidRows({
  columns,
  direction,
}: {
  columns: Column[]
  direction: 'against' | 'from'
}) {
  const rows = matchups(columns.map((c) => c[direction]))
  return (
    <tbody data-direction={direction}>
      <tr className={styles.group}>
        <th scope="rowgroup" colSpan={columns.length + 1}>
          <span>Rapid fire {direction}</span>
        </th>
      </tr>
      {rows.length === 0 ? (
        <tr>
          <th scope="row">Matchups</th>
          {columns.map((c, i) => (
            <td key={i}>{c[direction] ? 'None' : 'Unavailable'}</td>
          ))}
        </tr>
      ) : (
        rows.map(({ unit, factors }) => (
          <tr key={unit.id}>
            <th scope="row">
              <a href={catalogPath(unit)}>{label(unit.id)}</a>
            </th>
            {factors.map((factor: string | null, i: number) => (
              <td key={i}>
                {factor ? (
                  <b title={chance(factor) + ' chance of another shot'}>
                    ×{factor}
                  </b>
                ) : columns[i][direction] ? (
                  <span className={styles.none} aria-label="None">
                    —
                  </span>
                ) : (
                  'Unavailable'
                )}
              </td>
            ))}
          </tr>
        ))
      )}
    </tbody>
  )
}

function Matrix({
  selected,
  research,
  ships,
  custom,
}: {
  selected: ShipEntry[]
  research: Research
  ships: boolean
  custom: boolean
}) {
  const viewport = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const region = viewport.current!
    const head = region.querySelector('thead')!
    const against = region.querySelector('[data-direction="against"] th')!
    const incoming = region.querySelector('[data-direction="from"]')!
    // A sticky table cell is constrained by the entire table, not its row group.
    // Release the previous heading before the next one scrolls into its space.
    function updateDirection() {
      const boundary =
        region.getBoundingClientRect().top +
        region.clientTop +
        head.getBoundingClientRect().height +
        against.getBoundingClientRect().height
      region.toggleAttribute(
        'data-incoming',
        incoming.getBoundingClientRect().top <= boundary + 1,
      )
    }
    region.addEventListener('scroll', updateDirection)
    const observer = new ResizeObserver(() => {
      updateDirection()
      region.style.setProperty(
        '--head',
        head.getBoundingClientRect().height + 'px',
      )
      region.toggleAttribute(
        'data-short',
        region.scrollHeight <= region.clientHeight,
      )
      region.toggleAttribute(
        'data-wide',
        region.scrollWidth > region.clientWidth,
      )
    })
    observer.observe(head)
    observer.observe(region.querySelector('table')!)
    observer.observe(region)
    observer.observe(incoming)
    return () => {
      region.removeEventListener('scroll', updateDirection)
      observer.disconnect()
    }
  }, [])
  const columns = selected.map((entry) =>
    comparisonStats(entry, research, custom ? 'current' : 'base'),
  )
  const noun = ships ? 'Ship' : 'Defense'
  return (
    <>
      <div className={styles.jump}>
        <p aria-live="polite">
          Standard rules ·{' '}
          {custom
            ? research
                .filter((r) => r.level)
                .map((r) => label(r.research) + ' ' + r.level)
                .join(' · ')
            : 'Base stats'}
          <span className={styles.scrollHint}> · Scroll across for more</span>
        </p>
        <button
          type="button"
          onClick={() => {
            const region = viewport.current!
            const group = region.querySelector('[data-direction="against"]')!
            const head = region.querySelector('thead')!
            region.scrollTop +=
              group.getBoundingClientRect().top -
              head.getBoundingClientRect().bottom
            region.focus({ preventScroll: true })
            region.scrollIntoView({ block: 'nearest' })
          }}
        >
          Rapid fire ↓
        </button>
      </div>
      <div
        ref={viewport}
        className={styles.viewport}
        role="region"
        aria-label={noun + ' comparison'}
        tabIndex={0}
      >
        <table>
          <caption className="sr">
            {noun} statistics per unit with{' '}
            {custom ? 'custom research levels' : 'base values'}
          </caption>
          <thead>
            <tr>
              <th scope="col">Per unit</th>
              {selected.map(({ key }) => (
                <th scope="col" key={key.id}>
                  <a href={catalogPath(key)}>
                    <img
                      src={resolveCatalogArt(key).thumbnail}
                      alt=""
                      width={64}
                      height={64}
                    />
                    {label(key.id)}
                  </a>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>{statistics(columns, ships, custom)}</tbody>
          <RapidRows columns={columns} direction="against" />
          <RapidRows columns={columns} direction="from" />
        </table>
      </div>
      <p>
        <a href="/wiki/mechanics/rapid-fire/">Rapid fire</a> against lists
        targets. Rapid fire from lists attackers. A dash means no extra shot.
      </p>
      {ships ? (
        <p>
          The slowest ship sets the pace.{' '}
          <a href="/wiki/mechanics/flight-time/">Flight time and fuel</a> also
          depend on the route and speed setting. Fuel takes up cargo space.
        </p>
      ) : (
        <>
          {comparisonFacts(selected).map((f) => (
            <p key={f.label + f.value}>
              <strong>
                {f.label}
                {f.ids.length < selected.length
                  ? ' · ' + f.ids.map(label).join(', ')
                  : ''}
              </strong>{' '}
              — {f.value}
            </p>
          ))}
          <p>
            Defenses stay on their planet or moon.{' '}
            <a href="/wiki/mechanics/missiles/">Missiles</a> have separate
            rules.
          </p>
        </>
      )}
    </>
  )
}

export default function Comparison({ section, units }: Props) {
  const ships = section === 'ships'
  const [plan, setPlan] = useState<Plan | null>(null)
  const { ids, levels } = plan ?? read(section, units, '')
  useEffect(() => {
    setPlan(read(section, units, location.search))
  }, [section, units])
  const selected = ids.flatMap((id) => units.filter((u) => u.key.id === id))
  const research: Research = technologies(section).map((tech) => ({
    research: tech as Research[number]['research'],
    level: levels[tech] ?? 0,
  }))
  const custom = Object.values(levels).some(Boolean)
  function change(next: Plan) {
    setPlan(next)
    const query = new URLSearchParams()
    query.set('units', next.ids.join(','))
    for (const [name, value] of Object.entries(next.levels))
      if (value) query.set(name, String(value))
    history.replaceState(history.state, '', location.pathname + '?' + query)
  }
  return (
    <div
      className={styles.comparison}
      data-plan-pending={plan === null || undefined}
      data-pagefind-ignore=""
    >
      <div className={styles.controls}>
        <details>
          <summary>
            Choose {section} ({ids.length})
          </summary>
          <div className={styles.options}>
            {units.map(({ key }) => (
              <label key={key.id}>
                <input
                  type="checkbox"
                  checked={ids.includes(key.id)}
                  onChange={(e) =>
                    change({
                      levels,
                      ids: e.target.checked
                        ? [...ids, key.id]
                        : ids.filter((id) => id !== key.id),
                    })
                  }
                />
                {label(key.id)}
              </label>
            ))}
          </div>
          <div className={styles.actions}>
            <button
              onClick={() =>
                change({ levels, ids: units.map((u) => u.key.id) })
              }
            >
              Select all
            </button>
            <button onClick={() => change({ levels, ids: [] })}>
              Clear selection
            </button>
          </div>
        </details>
        <details>
          <summary>Research levels · {custom ? 'Custom' : 'Base'}</summary>
          <p>
            Enter completed levels to apply bonuses
            {ships ? ' and drive upgrades' : ''}. Leave levels at zero for base
            stats.
          </p>
          <div className={styles.levels}>
            {research.map(({ research, level }) => (
              <label key={research}>
                {label(research)}
                <input
                  type="number"
                  min="0"
                  max="4294967295"
                  inputMode="numeric"
                  placeholder="0"
                  value={level || ''}
                  onChange={(e) => {
                    const n = Number(e.currentTarget.value)
                    if (e.currentTarget.validity.valid && Number.isInteger(n))
                      change({ ids, levels: { ...levels, [research]: n } })
                  }}
                />
              </label>
            ))}
          </div>
          <button onClick={() => change({ ids, levels: {} })}>
            Reset to base stats
          </button>
        </details>
      </div>
      {selected.length ? (
        <Matrix
          selected={selected}
          research={research}
          ships={ships}
          custom={custom}
        />
      ) : (
        <p>Choose {section} above to start a comparison.</p>
      )}
    </div>
  )
}
