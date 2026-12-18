import { DockReceipt } from './keel/dispatch'
import { SalvageReport } from './salvage/report'
import { MoonLossReport } from './moon-destruction'
import { PhalanxReport } from './phalanx-report'
import { debrisResourceKinds, resourceKinds } from './debris-resources'
import { AbandonmentLosses } from './abandonment-losses'
import type { components } from '../contracts'
import { HistoricalAlliances, type PlayerAlliances } from './player-alliance'
import { BodyIllustration } from './body-illustration'
import { BodyIdentity } from './body-identity'
import { readCoordinates } from '../shell/galaxy-location'
import { CoordinateLink } from './coordinate-link'
import type { PlayerNames } from './player-label'
import { PlayerName } from './player-name'
import { CombatReport } from './combat-report'
import { Panel } from '../ui/panel'
import { Section } from '../ui/section'
import { Text } from '../ui/typography'
import { Heading } from '../ui/typography'
import styles from './report-observation.module.css'
import combatStyles from './combat-report.module.css'
import type { ReactNode } from 'react'
import { label } from '../ui/format'
import { NumberValue, ResourceQuantity } from '../ui/number-value'
import { DetectionPercent } from '../ui/detection'
import { reportKindLabel } from './report-preview'
import { reportLevel } from './report-level'
import { reportLevelArt } from './report-level-art'
import { CatalogImage } from '../ui/image-catalog'
import { groupReportBuildings } from './report-buildings'
import { groupReportResearch } from './report-research'
import type { ObservedLevel, ObservedLevelRow } from './report-buildings'
type RecordValue = Record<string, unknown>
const record = (v: unknown): RecordValue =>
  v !== null && typeof v === 'object' && !Array.isArray(v)
    ? (v as RecordValue)
    : {}
const text = (v: unknown) =>
  typeof v === 'string' || typeof v === 'number' ? String(v) : 'Unknown'
// Spy Contact historically encodes planet as an omitted kind and moon explicitly.
function SpyContactEndpoint({
  at,
  kind = 'Planet',
  role,
}: {
  at: unknown
  kind: unknown
  role: 'origin' | 'target'
}) {
  const body = kind === 'Moon' ? 'moon' : kind === 'Planet' ? 'planet' : null
  return (
    <>
      {body && `${role === 'origin' ? 'the' : 'your'} ${body} at `}
      <CoordinateLink
        at={at}
        target={body ?? 'planet'}
        label={body ? `${role} ${body}` : role}
      />
    </>
  )
}

const isCount = (value: unknown): value is string =>
  typeof value === 'string' && /^(0|[1-9][0-9]*)$/.test(value)

function renderResources(value: unknown, debris = false) {
  const resources = record(value)
  const kinds = debris
    ? debrisResourceKinds(resources.deuterium)
    : resourceKinds
  const amounts = kinds.flatMap((resource) => {
    const amount = resources[resource]
    return isCount(amount)
      ? [<ResourceQuantity key={resource} resource={resource} value={amount} />]
      : []
  })
  return amounts.length ? (
    <div
      className={styles.resources}
      role="group"
      aria-label="Resource amounts"
    >
      {amounts}
    </div>
  ) : null
}
function renderUnits(value: unknown, emptyLabel: string) {
  if (!Array.isArray(value)) return null
  if (!value.length) return <Text>{emptyLabel}</Text>
  const rows = value.flatMap((unit, i) => {
    const row = record(unit)
    const name = record(row.item).id ?? row.ship_type
    if (!isCount(row.count) || typeof name !== 'string' || !name.trim())
      return []
    return [
      <div key={i}>
        <dt>{label(name)}</dt>
        <dd>
          <NumberValue value={row.count} />
        </dd>
      </div>,
    ]
  })
  return rows.length ? <dl className={styles.grid}>{rows}</dl> : null
}
function Levels({
  rows,
  emptyLabel,
}: {
  rows: ObservedLevel[]
  emptyLabel: string
}) {
  return rows.length ? (
    <dl className={styles.levels}>
      {rows.map(([name, level]) => {
        const observed = reportLevel(level)
        const art = reportLevelArt(name)
        return (
          <div key={name} data-level-state={observed.state}>
            <dt>
              {art && (
                <CatalogImage
                  art={art}
                  className={styles.levelArt}
                  sizes="44px"
                  loading="lazy"
                />
              )}
              <span>{label(name)}</span>
            </dt>
            <dd>
              <span className={styles.levelCaption}>Level</span>{' '}
              <strong>{observed.value}</strong>
            </dd>
          </div>
        )
      })}
    </dl>
  ) : (
    <Text>{emptyLabel}</Text>
  )
}
function TitledLevels({
  rows,
  emptyLabel,
}: {
  rows: ObservedLevelRow[]
  emptyLabel: string
}) {
  return rows.length ? (
    rows.map(({ title, levels }) => (
      <div key={title} className={styles.levelRow}>
        <h4 className={styles.levelRowHeading}>{title}</h4>
        <Levels rows={levels} emptyLabel={emptyLabel} />
      </div>
    ))
  ) : (
    <Text>{emptyLabel}</Text>
  )
}
function knownLevels(value: unknown) {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return null
  const entries = Object.entries(value)
  const levels = entries.filter(
    ([, level]) => reportLevel(level).state !== 'unknown',
  )
  return entries.length && !levels.length ? null : Object.fromEntries(levels)
}

function observedValue(value: unknown) {
  const observation = record(value)
  return observation.visibility === 'Known' ? observation.value : undefined
}

function espionageSections(payload: RecordValue) {
  const buildings = knownLevels(observedValue(payload.buildings))
  const research = knownLevels(observedValue(payload.research))
  return [
    {
      key: 'resources',
      silhouette: 'metal-storage',
      title: 'Resources',
      content: renderResources(observedValue(payload.resources)),
    },
    {
      key: 'fleet',
      silhouette: 'battlecruiser',
      title: 'Stationed ships',
      content: renderUnits(observedValue(payload.fleet), 'No stationed ships'),
    },
    {
      key: 'defenses',
      silhouette: 'plasma-turret',
      title: 'Defenses',
      content: renderUnits(observedValue(payload.defenses), 'No defenses'),
    },
    {
      key: 'buildings',
      silhouette: 'metal-mine',
      title: 'Buildings',
      content: buildings && (
        <TitledLevels
          rows={groupReportBuildings(buildings, record(payload.target).kind)}
          emptyLabel="No buildings"
        />
      ),
    },
    {
      key: 'research',
      silhouette: 'energy-technology',
      title: 'Research',
      content: research && (
        <TitledLevels
          rows={groupReportResearch(research)}
          emptyLabel="No research"
        />
      ),
    },
  ]
}

function EspionageFindings({ payload }: { payload: RecordValue }) {
  const sections = espionageSections(payload)
  const missing = sections.filter(({ content }) => !content)
  const risk = missing.some(({ key }) => key === 'fleet' || key === 'defenses')
  return (
    <>
      {sections.map(
        ({ key, title, content }) =>
          content && (
            <Section key={key} className={styles.finding}>
              <Heading level={3}>{title}</Heading>
              {content}
            </Section>
          ),
      )}
      {missing.length > 0 && (
        <Section className={styles.finding}>
          <div className={styles.unknownHeading}>
            <Heading level={3}>Unknown</Heading>
            {risk && <span>The target may still be defended.</span>}
          </div>
          <ul className={styles.signals}>
            {missing.map(({ key, title, silhouette }) => (
              <li key={key}>
                <span aria-hidden="true" className={styles.echo}>
                  <span
                    style={{
                      maskImage: `url(/art/atlas/objects/${silhouette}-96.webp)`,
                    }}
                  />
                </span>
                {key === 'fleet' ? 'Ships' : title}
              </li>
            ))}
          </ul>
        </Section>
      )}
    </>
  )
}
function Risk({ value }: { value: unknown }) {
  const r = record(value)
  const ppm = r.probability_ppm
  if (typeof ppm !== 'number' && typeof r.detected !== 'boolean') return null
  return (
    <Text>
      {typeof ppm === 'number' && (
        <>
          Counterespionage: <DetectionPercent value={ppm} /> ({ppm} parts per
          million).{' '}
        </>
      )}
      {r.detected === true
        ? 'Detected — combat resolved.'
        : r.detected === false
          ? 'Undetected.'
          : null}
    </Text>
  )
}
type ObservationProps = {
  missionOrigin?: string
  siteName?: string
  payload: RecordValue
  viewer?: string
  playerNames?: PlayerNames
  playerAlliances?: PlayerAlliances
  combatActions?: ReactNode
  targetActions?: ReactNode
  hasReaderTitle?: boolean
  shared?: boolean
}
export function ReportObservation(props: ObservationProps) {
  return (
    <HistoricalAlliances.Provider value={props.playerAlliances ?? {}}>
      <ReportObservationContent {...props} />
    </HistoricalAlliances.Provider>
  )
}
function ReportObservationContent({
  missionOrigin,
  payload,
  siteName,
  viewer,
  playerNames,
  combatActions,
  targetActions,
  hasReaderTitle = false,
  shared = false,
}: ObservationProps) {
  const kind = payload.kind
  if (
    kind === 'MoonDestroyed' ||
    kind === 'MoonFleetRedirected' ||
    kind === 'MoonTargetLost'
  )
    return (
      <MoonLossReport
        notice={
          payload as
            | components['schemas']['MoonDestroyedPayload4']
            | components['schemas']['MoonFleetRedirectedPayload4']
            | components['schemas']['MoonTargetLostPayload4']
        }
      />
    )
  if (kind === 'Phalanx')
    return (
      <PhalanxReport
        observation={
          payload.observation as components['schemas']['PhalanxReport4']
        }
      />
    )
  if (kind === 'MoonCreated')
    return (
      <Panel
        as="section"
        aria-label="Report observation"
        className={styles.observation}
      >
        <Heading level={3}>Moon created</Heading>
        <Text>
          A moon formed from the debris of a battle at{' '}
          <CoordinateLink at={payload.coordinates} target="moon" />.
        </Text>
        <Text>
          {Number(payload.diameter_km).toLocaleString()} km diameter · 1 field
        </Text>
        <Text>
          The debris remains available to recycle. Ships and resources can be
          sent to your new moon.
        </Text>
      </Panel>
    )
  if (kind === 'PlanetAbandoned') {
    const abandonment =
      payload.abandonment as components['schemas']['Abandonment4']
    return (
      <Panel as="section" aria-label="Planet abandonment report">
        <Heading level={3}>Planet abandoned</Heading>
        <Text>
          All listed assets were permanently lost without refund. Completed
          research survives.
        </Text>
        <AbandonmentLosses losses={abandonment.losses} />
        <Text>
          Position available again:{' '}
          {new Date(abandonment.release_at).toLocaleString()} ·{' '}
          {new Date(abandonment.release_at)
            .toISOString()
            .replace('T', ' ')
            .replace('.000Z', ' UTC')}
        </Text>
      </Panel>
    )
  }
  if (kind === 'MissileImpact')
    return (
      <Panel
        as="section"
        aria-label="Missile impact report"
        className={styles.observation}
      >
        <Heading level={3}>Missile impact</Heading>
        <Text>
          <PlayerName player={text(payload.attacker)} names={playerNames} /> ·{' '}
          <CoordinateLink
            at={payload.origin}
            target={payload.origin_kind === 'Moon' ? 'moon' : 'planet'}
            label="origin"
          />{' '}
          →{' '}
          <CoordinateLink
            at={payload.target}
            target={payload.target_kind === 'Moon' ? 'moon' : 'planet'}
            label="target"
          />
        </Text>
        {payload.outcome === 'NoTarget' ? (
          <Text>
            The target was no longer available. No interceptors were consumed
            and no defenses were damaged.
          </Text>
        ) : (
          <>
            <dl className={styles.grid}>
              {[
                ['Sent', payload.sent],
                ['Intercepted', payload.intercepted],
                ['Penetrating', payload.penetrating],
                ...('interceptors_remaining' in payload
                  ? [
                      [
                        'Your interceptors remaining',
                        payload.interceptors_remaining,
                      ],
                    ]
                  : []),
              ].map(([name, value]) => (
                <div key={text(name)}>
                  <dt>{text(name)}</dt>
                  <dd>
                    <NumberValue value={text(value)} />
                  </dd>
                </div>
              ))}
            </dl>
            <Heading level={3}>Permanently destroyed defenses</Heading>
            {renderUnits(
              Object.entries(record(payload.destroyed)).map(([id, count]) => ({
                item: { id },
                count,
              })),
              'No defenses destroyed',
            )}
            <Text>Missile damage has no defense recovery or debris.</Text>
          </>
        )}
      </Panel>
    )
  if (kind === 'Colonized' || kind === 'ColonizationFailed') {
    const reasons: Record<string, string> = {
      Occupied: 'The position was occupied at arrival.',
      PositionLocked: 'The position was not unlocked at arrival.',
      ColonyCapacity: 'Your planet limit was full at arrival.',
    }
    return (
      <Panel
        as="section"
        aria-label="Report observation"
        className={styles.observation}
      >
        <Heading level={3}>
          {kind === 'Colonized' ? 'Colony established' : 'Colonization failed'}
        </Heading>
        <Text>
          Destination{' '}
          <CoordinateLink
            at={payload.destination_coordinates}
            label="destination"
          />
        </Text>
        {kind === 'Colonized' ? (
          <>
            <Text>
              Consumed one Colony Ship. {text(payload.fields)} fields ·{' '}
              {text(payload.diameter_km)} km diameter ·{' '}
              {text(payload.min_temperature)} to {text(payload.max_temperature)}{' '}
              °C.
            </Text>
            <Heading level={3}>Resources at founding</Heading>
            {renderResources(payload.resources)}
          </>
        ) : (
          <Text>
            {reasons[text(payload.reason)] ??
              'Arrival could not establish a colony.'}{' '}
            All ships and cargo return; fuel is not refunded.
          </Text>
        )}
        <Text>
          {typeof payload.return_at === 'number'
            ? `Return arrival: ${new Date(payload.return_at).toLocaleString()}.`
            : 'No ships remain to return; the fleet slot is released.'}
        </Text>
      </Panel>
    )
  }
  if (kind === 'Espionage') {
    const target = record(payload.target),
      activity = record(payload.activity)
    const coordinates = readCoordinates(target.coordinates)
    return (
      <Panel
        as="section"
        aria-label="Report observation"
        className={styles.observation}
      >
        {Object.keys(target).length > 0 && (
          <div className={styles.targetSection} aria-label="Espionage target">
            <Heading level={3} className={styles.targetHeading}>
              Target
            </Heading>
            <div className={styles.target}>
              <div className={styles.targetIdentity}>
                {coordinates && typeof target.body === 'string' && (
                  <BodyIllustration
                    body={{
                      id: target.body,
                      kind: target.kind === 'Moon' ? 'Moon' : 'Planet',
                      coordinates,
                    }}
                    className={styles.planet}
                    sizes="36px"
                  />
                )}
                <div className={styles.targetInfo}>
                  {typeof target.owner === 'string' && (
                    <span className={styles.targetName}>
                      <PlayerName player={target.owner} names={playerNames} />
                    </span>
                  )}
                  <span className={styles.targetDetails}>
                    <BodyIdentity
                      coordinatesHidden={shared && !target.coordinates}
                      name={target.name}
                      kind={target.kind === 'Moon' ? 'Moon' : 'Planet'}
                      at={target.coordinates}
                      label="target"
                    />
                  </span>
                </div>
              </div>
              {targetActions}
            </div>
          </div>
        )}
        <EspionageFindings payload={payload} />
        <footer className={styles.footnotes}>
          {typeof activity.type === 'string' &&
            activity.type !== 'Unknown' &&
            (activity.type !== 'Minutes' ||
              typeof activity.minutes === 'number') && (
              <Text>
                Activity before contact:{' '}
                {activity.type === 'Minutes'
                  ? `${text(activity.minutes)} minutes`
                  : text(activity.type)}
                .
              </Text>
            )}
          <Risk value={payload.counterespionage} />
        </footer>
      </Panel>
    )
  }
  if (kind === 'SpyContact')
    return (
      <Panel
        as="section"
        aria-label="Report observation"
        className={styles.observation}
      >
        <Text>
          <PlayerName player={text(payload.sender)} names={playerNames} /> sent
          probes from{' '}
          <SpyContactEndpoint
            at={payload.origin}
            kind={payload.origin_kind}
            role="origin"
          />{' '}
          to{' '}
          <SpyContactEndpoint
            at={payload.target}
            kind={payload.target_kind}
            role="target"
          />
          .
        </Text>
        <Risk value={payload} />
        <Text>The observer’s acquired intelligence is private.</Text>
      </Panel>
    )
  if (kind === 'ContactLost')
    return (
      <section aria-label="Report observation" className={combatStyles.report}>
        <header className={`${combatStyles.outcome} ${combatStyles.loss}`}>
          <p className={combatStyles.kicker}>
            Combat report ·{' '}
            <BodyIdentity
              at={payload.target}
              kind={
                payload.target_kind === 'Moon' ||
                payload.target_kind === 'Planet'
                  ? payload.target_kind
                  : undefined
              }
              label="target"
              coordinatesHidden={shared && !payload.target}
            />
          </p>
          <Heading level={2} className={combatStyles.result}>
            Your fleet was destroyed
          </Heading>
          <p className={combatStyles.explanation}>
            Contact lost in the first round. The defender’s outcome is unknown.
          </p>
        </header>
        <Heading level={3}>Your ships lost</Heading>
        {renderUnits(payload.own_lost_ships, 'No ships lost')}
        <div className={combatStyles.resources}>
          <div className={combatStyles.resourceGroup}>
            <h3>Your cargo lost</h3>
            {renderResources(payload.own_cargo_loss)}
          </div>
        </div>
      </section>
    )
  if (kind === 'Combat')
    return (
      <CombatReport
        payload={payload}
        viewer={viewer}
        playerNames={playerNames}
        actions={combatActions}
        shared={shared}
      />
    )

  if (
    [
      'Delivered',
      'Returned',
      'Recalled',
      'Harvested',
      'MissionFailed',
      'Deployed',
    ].includes(text(kind))
  )
    return (
      <Panel
        as="section"
        aria-label="Report observation"
        className={
          kind === 'Harvested'
            ? `${styles.observation} ${styles.harvest}`
            : styles.observation
        }
      >
        {!payload.route_observation && (
          <Text>
            {kind === 'Delivered' || payload.origin_coordinates ? (
              <>
                {!hasReaderTitle && reportKindLabel(text(kind)) + ' · '}
                {kind === 'Delivered' &&
                  typeof payload.origin_name === 'string' &&
                  `${payload.origin_name} `}
                <CoordinateLink
                  at={
                    kind === 'Delivered'
                      ? payload.origin
                      : payload.origin_coordinates
                  }
                  target={payload.origin_kind === 'Moon' ? 'moon' : 'planet'}
                  label="origin"
                />
                {kind === 'Returned' || kind === 'Recalled' ? ' ← ' : ' → '}
                {kind === 'Delivered' &&
                  typeof payload.target_name === 'string' &&
                  `${payload.target_name} `}
                {record(payload.destination).type === 'Site' ? (
                  <span>{siteName ?? 'Personal site'} · private operation</span>
                ) : (
                  <CoordinateLink
                    at={
                      kind === 'Delivered'
                        ? payload.target
                        : payload.destination_coordinates
                    }
                    target={
                      payload.target_kind === 'Moon' ||
                      (
                        payload.destination as
                          | { expected_kind?: string }
                          | undefined
                      )?.expected_kind === 'Moon'
                        ? 'moon'
                        : kind === 'Harvested'
                          ? 'debris'
                          : 'planet'
                    }
                    label="destination"
                  />
                )}
              </>
            ) : payload.target ? (
              <>
                {!hasReaderTitle && reportKindLabel(text(kind)) + ' · '}
                {'Destination '}
                <CoordinateLink at={payload.target} label="destination" />
              </>
            ) : (
              reportKindLabel(text(kind))
            )}
          </Text>
        )}
        {Boolean(payload.salvage || payload.route_observation) && (
          <SalvageReport
            origin={missionOrigin}
            payload={payload as components['schemas']['MissionOutcomePayload4']}
          />
        )}
        {kind === 'Harvested' && (
          <>
            <Heading level={3}>Harvested resources</Heading>
            {payload.harvested ? (
              renderResources(payload.harvested, true)
            ) : (
              <Text>
                Harvested amount unavailable. This older report recorded only
                total carried resources, including cargo loaded before
                departure.
              </Text>
            )}
          </>
        )}
        {kind === 'Delivered' && !!payload.keel && (
          <DockReceipt
            at={Number(payload.at)}
            receipt={payload.keel as components['schemas']['S001KeelReceipt']}
            origin={missionOrigin}
          />
        )}
        {!payload.route_observation &&
          !payload.keel &&
          'cargo' in payload &&
          (kind !== 'Harvested' || !payload.harvested) && (
            <>
              <Heading level={3}>
                {kind === 'Delivered' ||
                kind === 'Deployed' ||
                kind === 'Returned'
                  ? 'Delivered resources'
                  : 'Carried resources'}
              </Heading>
              {renderResources(payload.cargo)}
            </>
          )}
        {kind === 'Returned' && record(payload.destination).type === 'Site' && (
          <Text>
            This cargo reached the fleet’s return destination. Directive rewards
            are added automatically and are separate from this delivery.
          </Text>
        )}
        {'ships' in payload && (
          <>
            <Heading level={3}>Your ships</Heading>
            {renderUnits(payload.ships, 'No ships')}
          </>
        )}
      </Panel>
    )
  return <Text>This report version is unavailable in this client.</Text>
}
