import { WarfareReport } from './warfare/report'
import { combatForceGroups } from './combat-force-groups'
import type { components } from '../contracts'
import { MoonDestructionOutcome } from './moon-destruction'
import { MoonCreationSummary } from './moon-creation-summary'
import { ResourceSummary } from '../ui/number-value'
import type { ReactNode } from 'react'
import { BodyIdentity } from './body-identity'
import { PlayerName } from './player-name'
import type { PlayerNames } from './player-label'
import { Heading } from '../ui/typography'
import { Popover } from '../ui/popover'
import { CircleHelp } from 'lucide-react'
import { NumberValue, ResourceQuantity } from '../ui/number-value'
import {
  combatInteger,
  combatReportModel,
  type CombatForce,
  type Observation,
} from './combat-report-model'
import styles from './combat-report.module.css'

function Amount({
  value,
  divisor = 1,
}: {
  value: bigint | null
  divisor?: number
}) {
  return value === null ? (
    <>Unknown</>
  ) : (
    <NumberValue value={value} divisor={divisor} />
  )
}

function ForceTable({
  force,
  recovery = false,
  settled = false,
}: {
  force: Pick<CombatForce, 'rows' | 'name' | 'side'>
  recovery?: boolean
  settled?: boolean
}) {
  return (
    <div
      className={styles.tableScroll}
      tabIndex={0}
      role="region"
      aria-label={`${force.side} ${force.name} unit counts`}
    >
      <table className={styles.units}>
        <thead>
          <tr>
            <th scope="col">Unit</th>
            <th scope="col">Start</th>
            <th scope="col">Survived</th>
            {recovery && <th scope="col">Recovered</th>}
            <th scope="col">{settled ? 'Lost' : 'Destroyed'}</th>
          </tr>
        </thead>
        {combatForceGroups(force).map((group) => (
          <tbody key={group.title ?? 'units'}>
            {group.title && (
              <tr>
                <th
                  scope="rowgroup"
                  colSpan={recovery ? 5 : 4}
                  className={styles.unitGroup}
                >
                  {group.title}
                </th>
              </tr>
            )}
            {group.rows.map((row) => (
              <tr key={row.key}>
                <th scope="row">{row.name}</th>
                <td>
                  <Amount value={row.start} />
                </td>
                <td>
                  <Amount value={row.finish} />
                </td>
                {recovery && (
                  <td>
                    <Amount value={row.recovered} />
                  </td>
                )}
                <td
                  className={
                    (settled ? row.permanent : row.lost) === 0n
                      ? undefined
                      : styles.lossNumber
                  }
                >
                  <Amount value={settled ? row.permanent : row.lost} />
                </td>
              </tr>
            ))}
          </tbody>
        ))}
      </table>
      {!force.rows.length && <p className={styles.note}>No units.</p>}
    </div>
  )
}
function Fire({ value }: { value: Observation }) {
  return (
    <dl className={styles.fire}>
      <div>
        <dt>Shots fired</dt>
        <dd>
          <Amount value={combatInteger(value.shots)} />
        </dd>
      </div>
      <div>
        <dt>Attack power</dt>
        <dd>
          <Amount
            value={combatInteger(value.raw_attack_ticks)}
            divisor={100000}
          />
        </dd>
      </div>
      <div>
        <dt>Shield damage dealt</dt>
        <dd>
          <Amount
            value={combatInteger(value.shield_removed_ticks)}
            divisor={100000}
          />
        </dd>
      </div>
      <div>
        <dt>Hull damage dealt</dt>
        <dd>
          <Amount
            value={combatInteger(value.hull_removed_ticks)}
            divisor={100000}
          />
        </dd>
      </div>
      <div>
        <dt>
          <Popover
            label="Explosions caused"
            className={styles.explosionHelp}
            trigger={
              <>
                Explosions caused <CircleHelp size={14} aria-hidden="true" />
              </>
            }
          >
            <p>
              Counts successful random hull explosions. Units destroyed directly
              by hull damage do not count, so losses can be higher even when
              this is zero.
            </p>
            <p>
              After a hit that does not bounce, a unit still alive at 70% hull
              or less rolls for an explosion. The chance equals the percentage
              of hull lost: 30% at 70% hull remaining, 60% at 40% remaining.
            </p>
          </Popover>
        </dt>
        <dd>
          <Amount value={combatInteger(value.explosions)} />
        </dd>
      </div>
    </dl>
  )
}
function ForceCard({ force }: { force: CombatForce }) {
  const recovered = force.recovered !== null && force.recovered > 0n
  return (
    <article
      className={styles.force}
      aria-label={`${force.side} ${force.name}`}
    >
      <header className={styles.forceHeader}>
        <span className={styles.side}>{force.side}</span>
        <h3>
          <PlayerName player={force.owner} fallback={force.name} />
        </h3>
      </header>
      <p className={styles.forceLocation}>
        <span className={styles.note}>
          {force.side === 'Attacker' ? 'Origin' : 'Location'} ·{' '}
        </span>
        {force.location ? (
          <BodyIdentity
            {...force.location}
            label={
              force.side === 'Attacker'
                ? 'attacker origin'
                : 'defender location'
            }
          />
        ) : (
          <span className={styles.note}>Not recorded</span>
        )}
      </p>
      <div className={styles.strength}>
        <strong>
          <Amount value={force.start} />
        </strong>
        <span aria-label="to">→</span>
        <strong>
          <Amount value={force.finish} />
        </strong>
        <span className={styles.note}>survived</span>
      </div>
      <p className={styles.lossSummary}>
        <Amount value={force.permanent} /> permanently lost
        {recovered && (
          <>
            {' '}
            · <Amount value={force.recovered} /> defenses recovered
          </>
        )}
      </p>
      <p className={styles.technology}>
        {force.technology ? (
          <>
            Weapons {force.technology[0]} · Shields {force.technology[1]} ·
            Armour {force.technology[2]}
          </>
        ) : (
          'Technology levels not recorded'
        )}
      </p>
      <ForceTable force={force} recovery={recovered} settled />
    </article>
  )
}
export function CombatReport({
  payload,
  viewer,
  playerNames,
  actions,
  shared = false,
}: {
  payload: Observation
  viewer?: string
  playerNames?: PlayerNames
  actions?: ReactNode
  shared?: boolean
}) {
  const report = combatReportModel(payload, viewer, playerNames, shared)
  return (
    <section aria-label="Report observation" className={styles.report}>
      <header className={`${styles.outcome} ${styles[report.tone]}`}>
        <p className={styles.kicker}>
          Combat report ·{' '}
          <BodyIdentity
            coordinatesHidden={shared && !payload.target}
            name={payload.target_name}
            kind={payload.target_kind}
            at={payload.target}
            label="target"
          />
          {report.bothSides
            ? ' · You fought on both sides'
            : report.side && ` · You were the ${report.side.toLowerCase()}`}
        </p>
        <Heading level={2} className={styles.result}>
          {report.symbol && <span aria-hidden="true">{report.symbol} </span>}
          {report.title}
        </Heading>
        <p className={styles.explanation}>
          {report.explanation} {report.rounds.length}{' '}
          {report.rounds.length === 1 ? 'round' : 'rounds'}.
        </p>
        {report.returnAt !== null && (
          <p className={styles.note}>
            Survivors return {new Date(report.returnAt).toLocaleString()}.
          </p>
        )}
        {report.ownReturns.map((fleet) => (
          <p className={styles.note} key={fleet.fleet}>
            Your fleet
            {fleet.origin &&
              ` to [${fleet.origin.galaxy}:${fleet.origin.system}:${fleet.origin.position}]`}{' '}
            returns {new Date(fleet.returnAt).toLocaleString()}. Loot:{' '}
            <ResourceSummary
              value={{
                metal: String(fleet.loot.metal ?? '0'),
                crystal: String(fleet.loot.crystal ?? '0'),
                deuterium: String(fleet.loot.deuterium ?? '0'),
              }}
            />
          </p>
        ))}
        {report.noReturn && (
          <p className={styles.note}>No surviving return fleet.</p>
        )}
        {report.espionage && (
          <p className={styles.note}>
            Combat followed detection during espionage. No loot is taken.
          </p>
        )}
        {!shared && payload.warfare != null && (
          <WarfareReport
            impact={payload.at}
            note={payload.warfare}
            className={styles.note}
          />
        )}
      </header>
      {payload.moon_destruction || payload.mission === 'DestroyMoon' ? (
        <MoonDestructionOutcome
          outcome={
            payload.moon_destruction as
              | components['schemas']['MoonDestructionResult4']
              | undefined
          }
        />
      ) : null}
      <MoonCreationSummary value={payload.moon_creation} />
      {actions && <div className={styles.actions}>{actions}</div>}
      <div className={styles.resources}>
        {report.resources.map((group) => (
          <div className={styles.resourceGroup} key={group.key}>
            <h3>{group.title}</h3>
            <dl>
              {group.values.map(({ resource, value }) => (
                <div key={resource}>
                  <dt>{resource}</dt>
                  <dd>
                    <ResourceQuantity resource={resource} value={value} />
                  </dd>
                </div>
              ))}
            </dl>
          </div>
        ))}
      </div>
      <section aria-label="Forces and losses" className={styles.forceSection}>
        <div className={styles.sectionHeading}>
          <Heading level={3}>Forces & losses</Heading>
          <p className={styles.note}>
            {payload.mission === 'DestroyMoon'
              ? 'These counts reflect combat before the destruction attempt.'
              : 'Lost excludes recovered defenses.'}
          </p>
        </div>
        <div className={styles.sides}>
          {report.forces.map((force) => (
            <ForceCard key={force.key} force={force} />
          ))}
        </div>
      </section>
      <section aria-label="Combat rounds" className={styles.roundSection}>
        <div className={styles.sectionHeading}>
          <Heading level={3}>How the battle unfolded</Heading>
          <p className={styles.note}>
            Each row follows the same units from start to finish.
          </p>
        </div>
        {!report.rounds.length && (
          <p className={styles.note}>No combat rounds recorded.</p>
        )}
        {report.rounds.map((round) => (
          <details key={String(round.number)} className={styles.round}>
            <summary>
              <span className={styles.roundLabel}>
                Round {String(round.number)}
              </span>
              <span className={styles.roundSummary}>
                {round.forces.map((force) => (
                  <span key={force.key}>
                    <span className={styles.side}>
                      {force.side} ·{' '}
                      <PlayerName player={force.owner} fallback={force.name} />
                    </span>
                    <span>
                      <Amount value={force.start} /> →{' '}
                      <Amount value={force.finish} />{' '}
                      <span className={styles.lossNumber}>
                        (−
                        <Amount value={force.lost} />)
                      </span>
                    </span>
                  </span>
                ))}
              </span>
              <span className={styles.expand} aria-hidden="true">
                +
              </span>
            </summary>
            <div className={styles.roundBody}>
              {round.legacy && (
                <div className={styles.legacy}>
                  <p>
                    This older report recorded shots and damage for both sides
                    combined. Per-player damage is unavailable.
                  </p>
                  <Fire value={round.combined} />
                </div>
              )}
              <div className={styles.sides}>
                {round.forces.map((force) => (
                  <article
                    className={styles.roundForce}
                    key={force.key}
                    aria-label={`Round ${String(round.number)} ${force.side} ${force.name}`}
                  >
                    <h4>
                      {force.side} ·{' '}
                      <PlayerName player={force.owner} fallback={force.name} />
                    </h4>
                    {force.fire ? (
                      <>
                        <p className={styles.note}>
                          Fire into the opposing force · damage in points
                        </p>
                        <Fire value={force.fire} />
                      </>
                    ) : (
                      !round.legacy && (
                        <p className={styles.note}>
                          Damage not recorded for this participant.
                        </p>
                      )
                    )}
                    <ForceTable force={force} />
                  </article>
                ))}
              </div>
            </div>
          </details>
        ))}
      </section>
      <details className={styles.rules}>
        <summary>How to read this battle</summary>
        <div>
          <p>
            <strong>Both sides fire.</strong> Every unit present at the start of
            a round gets to fire, even if destroyed in that round. Targets are
            chosen at random; rapid fire can add shots.
          </p>
          <p>
            <strong>Shields, then hull.</strong> Shields recharge between
            rounds. Hull damage carries over. Attack power is the raw firepower
            sent; shield and hull damage are the amounts actually removed. Very
            weak hits can bounce off shields.
          </p>
          <p>
            <strong>Explosions matter.</strong> Damaged units can explode before
            their hull reaches zero. Hull damage does not include the remaining
            hull lost in an explosion. A higher attack stat alone does not
            guarantee a win.
          </p>
          <p>
            <strong>Recovery happens afterward.</strong> Destroyed defenses can
            be restored after the battle. “Lost” excludes recovered defenses;
            they did not survive the fighting. Ships do not recover.
          </p>
        </div>
      </details>
    </section>
  )
}
