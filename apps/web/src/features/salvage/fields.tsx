import { ArrowUpRight, Check, Crosshair, Radar } from 'lucide-react'
import { Button } from '../../ui/button'
import { Heading } from '../../ui/typography'
import { useGameScreen } from '../../shell/screen-context'
import { CoordinateLink } from '../coordinate-link'
import type { Briefing } from './actions'
import styles from './briefing.module.css'

export function Fields({ data }: { data: Briefing }) {
  const { view, prepareDispatch } = useGameScreen()
  const fields = [
    {
      label: 'Starter field',
      at: data.field,
      available: data.field_available,
      art: 'medium',
    },
    {
      label: 'Rich field',
      at: data.rich,
      available: data.rich_available,
      art: 'large',
    },
  ]
  const canHarvest = view.capabilities.some(
    (c) => c.capability === 'Harvest' && c.enabled,
  )
  const canScout = view.capabilities.some(
    (c) => c.capability === 'Espionage' && c.enabled,
  )
  const buoy = data.buoy
  return (
    <section
      id="salvage-fields"
      tabIndex={-1}
      className={styles.salvage}
      aria-label="Salvage and first hunt"
    >
      <div className={styles.scene}>
        <div className={styles.kicker}>
          <Crosshair size={16} aria-hidden /> Your mission
        </div>
        <Heading level={3}>Salvage the wreckage</Heading>
      </div>
      <div className={styles.body}>
        <p>
          Send recyclers to collect resources and search for artifacts. These
          fields are public. Other captains can reach them first.
        </p>
        <div className={styles.fields}>
          {fields.map(
            ({ label, at, available, art }) =>
              at && (
                <div
                  key={label}
                  className={styles.field}
                  data-cleared={!available || undefined}
                >
                  <img
                    src={`/art/debris/debris-${art}.webp`}
                    width="48"
                    height="48"
                    alt=""
                  />
                  <div>
                    <strong>{label}</strong>
                    {available && (
                      <CoordinateLink
                        target="debris"
                        at={at}
                        label={label.toLowerCase()}
                        inline
                      />
                    )}
                  </div>
                  {!available ? (
                    <span>Cleared</span>
                  ) : (
                    canHarvest && (
                      <Button
                        variant={
                          at === data.field &&
                          data.relief_claimed &&
                          !buoy &&
                          !data.hunt_complete
                            ? 'primary'
                            : 'secondary'
                        }
                        size="small"
                        aria-label={`Plan harvest at ${label.toLowerCase()}`}
                        onClick={() =>
                          prepareDispatch({
                            coordinates: at,
                            mission: 'Harvest',
                            targetKind: 'debris',
                            suggestRecyclers: true,
                          })
                        }
                      >
                        Plan harvest <ArrowUpRight size={16} aria-hidden />
                      </Button>
                    )
                  )}
                </div>
              ),
          )}
        </div>
        {!data.field && !data.rich && (
          <p>
            {data.relief_open && !data.relief_claimed
              ? 'Claim your relief ships to get field coordinates.'
              : 'No fields assigned yet.'}
          </p>
        )}
        {data.field && !data.field_available && !data.rich_available && (
          <p>Both fields are empty. Look for more debris in Galaxy.</p>
        )}
        <div className={styles.hunt}>
          {data.hunt_complete ? (
            <strong className={styles.success}>
              <Check size={16} aria-hidden /> First hunt complete · You took
              loot from the Sons.
            </strong>
          ) : data.recruitment?.membership === 'sons' ? (
            <>
              <strong>Protect the claim</strong>
              <p>
                Your alliance marked the wreckage. See your private orders above
                to guard the fuel.
              </p>
            </>
          ) : buoy ? (
            <>
              <strong>First hunt · Station located</strong>
              <p>
                Your buoy points to {buoy.name}{' '}
                <CoordinateLink at={buoy.coordinates} inline />. Scout its
                defenses before you raid. Take loot to complete the hunt.
              </p>
              {canScout && (
                <Button
                  size="small"
                  variant="secondary"
                  onClick={() =>
                    prepareDispatch({
                      coordinates: buoy.coordinates,
                      mission: 'Espionage',
                      targetKind: 'planet',
                    })
                  }
                >
                  <Radar size={16} aria-hidden /> Plan a scouting flight
                </Button>
              )}
            </>
          ) : (
            <>
              <strong>First hunt · Find a Sons buoy</strong>
              <p>
                Harvest a starter field to recover a claim buoy. Its return
                address reveals a Sons station you can scout and raid.
              </p>
            </>
          )}
        </div>
      </div>
    </section>
  )
}
