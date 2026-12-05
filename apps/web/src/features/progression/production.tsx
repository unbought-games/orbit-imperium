import { useStore } from 'zustand'
import { activeGameplayBanUntil } from '../../client-model/game-projection'
import { ErrorBannerMessage } from '../../ui/error-banner'
import { NumberValue, ResourceQuantity } from '../../ui/number-value'
import { Button } from '../../ui/button'
import { Section } from '../../ui/section'
import { useProductionAutosave } from './use-production-autosave'
import { label } from '../../ui/format'
import { type ProgressionProps } from './shared'
import styles from './production.module.css'
export function Production({
  coordinator: model,
  view,
  body,
}: Pick<ProgressionProps, 'coordinator' | 'view' | 'body'>) {
  const production = view.progression.production.find(
    (x) => x.body === body.id,
  )!
  const banned = useStore(
    model.store,
    (state) => activeGameplayBanUntil(state) !== null,
  )
  const autosave = useProductionAutosave(model, body.id)
  const rows = [
    ['metal_mine', 'MetalMine'],
    ['crystal_mine', 'CrystalMine'],
    ['deuterium_synthesizer', 'DeuteriumSynthesizer'],
    ['solar_plant', 'SolarPlant'],
    ['fusion_reactor', 'FusionReactor'],
    ['solar_satellite', 'SolarSatellite'],
  ] as const
  return (
    <Section aria-label="Production controls" className={styles.production}>
      <div className={styles.factor}>
        <strong>
          {view.protocol === 4 && view.vacation?.active ? (
            'Vacation mode · Base income only'
          ) : (
            <>
              Production factor:{' '}
              <NumberValue value={production.utilization} divisor={10000} />%
            </>
          )}
        </strong>
      </div>
      <div className={styles.totals}>
        {(['metal', 'crystal', 'deuterium'] as const).map((name) => (
          <div key={name}>
            <span>{name}</span>
            <strong>
              <ResourceQuantity
                resource={name}
                value={
                  name === 'deuterium'
                    ? `${production.net_deuterium_per_hour.sign === 'Negative' ? '-' : ''}${production.net_deuterium_per_hour.magnitude}`
                    : production.gross_per_hour[name]
                }
              />
            </strong>
            <small>/ hour</small>
          </div>
        ))}
        <div>
          <span>Energy balance</span>
          <strong
            className={
              BigInt(production.energy_supply) <
              BigInt(production.energy_demand)
                ? styles.negative
                : undefined
            }
          >
            <ResourceQuantity
              resource="energy"
              value={(
                BigInt(production.energy_supply) -
                BigInt(production.energy_demand)
              ).toString()}
            />
          </strong>
          <small>
            <ResourceQuantity
              resource="energy"
              value={production.energy_supply}
            />{' '}
            supplied /{' '}
            <ResourceQuantity
              resource="energy"
              value={production.energy_demand}
            />{' '}
            demanded
          </small>
        </div>
      </div>
      <div>
        <table className={styles.table} aria-label="Production settings">
          <thead>
            <tr>
              <th scope="col">Producer</th>
              <th scope="col">Level / quantity</th>
              <th scope="col">
                {view.protocol === 4 && view.vacation?.active
                  ? 'Saved setting'
                  : 'Output'}
              </th>
            </tr>
          </thead>
          <tbody>
            {rows
              .filter(([key]) => production.editable.includes(key))
              .map(([key, building]) => (
                <tr key={key}>
                  <th scope="row">{label(building)}</th>
                  <td data-label={building === 'SolarSatellite' ? 'Qty' : 'Lv'}>
                    {building === 'SolarSatellite' ? (
                      <NumberValue
                        value={
                          body.inventories.find(
                            (x) =>
                              x.item.kind === 'Ship' &&
                              x.item.id === 'SolarSatellite',
                          )?.count ?? '0'
                        }
                      />
                    ) : (
                      (body.levels[building as keyof typeof body.levels] ?? '—')
                    )}
                  </td>
                  <td>
                    <div className={styles.slider}>
                      <input
                        disabled={
                          banned ||
                          (view.protocol === 4 && !!view.vacation?.active)
                        }
                        type="range"
                        min={0}
                        max={100}
                        step={10}
                        aria-valuetext={`${autosave.settings?.[key] ?? production.settings[key]}%`}
                        onPointerUp={autosave.flush}
                        onPointerCancel={autosave.flush}
                        onKeyUp={autosave.flush}
                        onBlur={autosave.flush}
                        data-analytics="set_production"
                        aria-label={`${label(key)} production`}
                        value={
                          autosave.settings?.[key] ?? production.settings[key]
                        }
                        onChange={(event) =>
                          autosave.change(
                            key,
                            Number(
                              event.target.value,
                            ) as (typeof production.settings)[typeof key],
                          )
                        }
                      />
                      <span aria-hidden="true" className={styles.percentage}>
                        {autosave.settings?.[key] ?? production.settings[key]}%
                      </span>
                    </div>
                    {key === 'fusion_reactor' && production.fusion_reactor && (
                      <span>
                        <ResourceQuantity
                          resource="energy"
                          value={production.fusion_reactor.energy_supply}
                        />{' '}
                        supplied
                        {' · '}
                        <ResourceQuantity
                          resource="deuterium"
                          value={production.fuel_deuterium_per_hour}
                        />{' '}
                        fuel / hour
                        {production.settings.fusion_reactor > 0 &&
                          (body.levels.FusionReactor ?? 0) > 0 &&
                          BigInt(production.fuel_utilization) < 1000000n && (
                            <>
                              {' '}
                              · Fuel limited:{' '}
                              <NumberValue
                                value={production.fuel_utilization}
                                divisor={10000}
                              />
                              % of requested output
                            </>
                          )}
                      </span>
                    )}
                    {key === 'solar_satellite' &&
                      production.solar_satellite && (
                        <span>
                          {' '}
                          ·{' '}
                          <ResourceQuantity
                            resource="energy"
                            value={production.solar_satellite.energy_supply}
                          />{' '}
                          supplied
                          {' · '}
                          <ResourceQuantity
                            resource="energy"
                            value={production.solar_satellite.unit_energy}
                          />{' '}
                          per satellite at 100%
                        </span>
                      )}
                  </td>
                </tr>
              ))}
          </tbody>
        </table>
        <div className={styles.save}>
          {autosave.error ? (
            <ErrorBannerMessage>
              <div role="group" aria-label="Production settings error">
                <p role="alert">{autosave.error}</p>
                <Button type="button" onClick={() => void autosave.retry()}>
                  Retry production changes
                </Button>
              </div>
            </ErrorBannerMessage>
          ) : (
            <span role="status">
              {view.protocol === 4 && view.vacation?.active
                ? 'These saved settings resume when you leave vacation mode.'
                : autosave.status}
            </span>
          )}
        </div>
      </div>
      <details className={styles.notes}>
        <summary>Production rules and unavailable sources</summary>
        {rows.some(([key]) => !production.editable.includes(key)) && (
          <p>
            Unavailable:{' '}
            {rows
              .filter(([key]) => !production.editable.includes(key))
              .map(([, building]) => label(building))
              .join(', ')}
            .
          </p>
        )}
        <p>
          Deuterium fuel:{' '}
          <ResourceQuantity
            resource="deuterium"
            value={production.fuel_deuterium_per_hour}
          />{' '}
          / hour · Net deuterium:{' '}
          <ResourceQuantity
            resource="deuterium"
            value={
              BigInt(production.net_deuterium_per_hour.magnitude) *
              (production.net_deuterium_per_hour.sign === 'Negative' ? -1n : 1n)
            }
          />{' '}
          / hour · Fuel utilization:{' '}
          <NumberValue value={production.fuel_utilization} divisor={10000} />
          %.
        </p>
        {production.fusion_reactor && (
          <p>
            At zero deuterium, Fusion automatically reduces output to what
            ongoing production can fuel. Without fuel or external solar power,
            it cannot start.
          </p>
        )}
        <p>
          Rates use saved settings. Deuterium is shown net of fuel use. Full
          storage suppresses new income; fuel consumption continues and excess
          resources remain usable. Energy and fuel shortages reduce output
          without changing your settings.
        </p>
      </details>
    </Section>
  )
}
