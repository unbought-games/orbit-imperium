import { Timestamp } from '../../ui/timestamp'
import { Factory, Hammer, Rocket } from 'lucide-react'
import { useState, useRef, useLayoutEffect, type ReactNode } from 'react'
import { Button, ButtonLink } from '../../ui/button'
import { Link } from '../../ui/link'
import { Disclosure } from '../../ui/disclosure'
import { ResourceMark } from '../../ui/resource-mark'
import { routeTarget } from '../../shell/route-target'
import { catalogSlug } from '../../shell/catalog-routes'
import { MissionScene } from '../salvage/mission-story'
import type { Action, Briefing } from '../salvage/actions'
import {
  duration,
  itemName,
  hasStock,
  orderPage,
  restriction,
  type Stock,
  type Yard,
  type MobilizationData,
} from './orders'
import styles from './scene.module.css'

function Materials({ stock }: { stock: Stock }) {
  return (
    <span className={styles.materials}>
      {(['metal', 'crystal', 'deuterium'] as const).map(
        (k) =>
          stock[k] > 0 && (
            <span
              key={k}
              title={k}
              aria-label={stock[k].toLocaleString() + ' ' + k}
            >
              <ResourceMark resource={k} width={18} height={18} />
              {stock[k].toLocaleString()}
            </span>
          ),
      )}
    </span>
  )
}

function Supplies({ m, universe }: { m: MobilizationData; universe: string }) {
  return m.supplies.map((s) => {
    const y = m.yards.find((x) => x.planet === s.planet)
    return (
      <div className={styles.supply} key={s.due}>
        <strong>
          Civilian depot ·{' '}
          {y ? y.name + ' [' + y.coordinates + ']' : 'Former planet'}
        </strong>
        {s.cargo && s.at ? (
          <div>
            {hasStock(s.cargo) ? (
              <>
                Unloaded <Materials stock={s.cargo} />{' '}
                <Timestamp value={s.at} defaultView="local" />. Stock can be
                raided until you spend it.
              </>
            ) : (
              <>
                No materials needed{' '}
                <Timestamp value={s.at} defaultView="local" />.
              </>
            )}
          </div>
        ) : (
          <div>
            {!y ? (
              'Delivery blocked.'
            ) : m.closed ? (
              'Delivery window closed.'
            ) : m.stopped || m.restricted ? (
              'Delivery on hold.'
            ) : (
              <>
                Supplies due <Timestamp value={s.due} />.
              </>
            )}{' '}
            Crews cover missing inputs for up to {s.kits.toLocaleString()}{' '}
            satellites.
          </div>
        )}
        {y && (
          <ButtonLink
            variant={s === m.supplies.at(-1) ? 'primary' : 'secondary'}
            {...routeTarget(universe, 'shipyard', y.planet, 'SolarSatellite')}
          >
            Review satellite order
          </ButtonLink>
        )}
      </div>
    )
  })
}

function Orders({
  yard,
  universe,
  installed,
  children,
  secondary,
  free,
}: {
  yard: Yard
  universe: string
  children?: ReactNode
  free: number
  secondary: boolean
  installed: boolean
}) {
  const [first, ...rest] = yard.jobs
  if (!first) return children
  const needsField =
    orderPage(first.item) === 'facilities' && free === (installed ? 0 : 1)
  function row(j: typeof first) {
    return (
      <div key={j.item} className={styles.row}>
        <img
          src={'/art/atlas/objects/' + catalogSlug(j.item) + '-96.webp'}
          width="44"
          height="44"
          alt=""
        />
        <span>
          {itemName(j.item)}
          <br />
          <Materials stock={j.cost} />
        </span>
        <span className={styles.time}>
          {duration(j.before)} → <strong>{duration(j.after)}</strong>
        </span>
      </div>
    )
  }
  return (
    <div>
      {children}
      <div className={styles.caption}>
        {installed ? 'At installation' : 'Build time'} · before → after
      </div>
      {row(first)}
      {needsField && (
        <div>
          {!installed && 'This uses your last field. '}Free a field before
          ordering {itemName(first.item)}.
        </div>
      )}
      {!installed && hasStock(first.short) && !hasStock(yard.aid) && (
        <div>
          Still needed <Materials stock={first.short} />
        </div>
      )}
      <div className={styles.buttons}>
        {installed && !needsField && (
          <ButtonLink
            variant={secondary ? 'secondary' : 'primary'}
            {...routeTarget(
              universe,
              orderPage(first.item),
              yard.planet,
              first.item,
            )}
          >
            <Rocket size={16} aria-hidden />
            Review {itemName(first.item)} order
          </ButtonLink>
        )}
        {!!rest.length && (
          <Disclosure
            summary="Compare other orders"
            onToggle={(event) => {
              const el = event.currentTarget
              if (
                el.open &&
                el.getBoundingClientRect().bottom > window.innerHeight - 135
              )
                el.scrollIntoView({ block: 'center', behavior: 'instant' })
            }}
          >
            {rest.map(row)}
          </Disclosure>
        )}
      </div>
    </div>
  )
}

type Props = {
  data: Briefing
  origin: string
  universe: string
  busy: boolean
  act: (a: Action) => void
  yardProblem?: ReactNode
  installing?: boolean
}
export function Mobilization(props: Props) {
  const m = props.data.mobilization
  if (!m || !m.yards.length) return null
  return <Foundry {...props} m={m} />
}

function Foundry({
  data,
  m,
  origin,
  universe,
  busy,
  act,
  yardProblem,
  installing,
}: Props & { m: MobilizationData }) {
  const [selection, select] = useState(origin)
  const [review, setReview] = useState<string>()
  const [arrivedWithReceipt] = useState(!!m.receipt)
  const y =
    m.receipt?.yard ?? m.yards.find((x) => x.planet === selection) ?? m.yards[0]
  const live = m.yards.find((x) => x.planet === y.planet)
  const receipt = m.receipt
  const reason = restriction(m, y)
  const reviewing = review === y.quote && !reason
  const anchor = useRef<HTMLDivElement>(null)
  const phase = yardProblem
    ? 'error'
    : receipt
      ? 'receipt'
      : reviewing
        ? 'review'
        : 'choose'
  const previous = useRef(phase)
  useLayoutEffect(() => {
    if (previous.current !== phase) {
      previous.current = phase
      anchor.current?.focus({ preventScroll: true })
      const bounds = anchor.current?.getBoundingClientRect()
      if (
        bounds &&
        (bounds.top < 72 || bounds.bottom > window.innerHeight - 135)
      ) {
        anchor.current?.scrollIntoView({ block: 'start', behavior: 'instant' })
      }
    }
  }, [phase])
  const latest = m.supplies.at(-1)
  const destination = latest && m.yards.find((x) => x.planet === latest.planet)
  const heading =
    latest && destination
      ? latest.at
        ? 'Satellite receipt'
        : 'Satellite reserve'
      : receipt
        ? 'Factory installed'
        : 'Build ships faster'
  if (m.closed && !receipt)
    return (
      <MissionScene
        art="nanite-factory"
        title="Shipyard shift ended"
        priority={20}
      >
        <div className={styles.body}>
          <Supplies m={m} universe={universe} />
          <div>
            The civilian crew closed the free installation line{' '}
            <Timestamp value={m.end} defaultView="local" />. Your own yards
            still take orders.
          </div>
          <Link {...routeTarget(universe, 'shipyard', y.planet)}>
            Visit {y.name} [{y.coordinates}]
          </Link>
        </div>
      </MissionScene>
    )
  return (
    <MissionScene
      title={heading}
      art="nanite-factory"
      summary={
        receipt
          ? 'View your factory and orders'
          : m.stopped
            ? 'Crews on standby'
            : 'One free Nanite Factory level'
      }
      priority={arrivedWithReceipt || m.closed || m.stopped ? 45 : 65}
    >
      <div className={styles.scene}>
        <div className={styles.body}>
          <Supplies m={m} universe={universe} />
          {!receipt && (
            <>
              <div>
                Before launch, take{' '}
                <strong>one free Nanite Factory level</strong> on one planet.{' '}
                {data.keel?.sons
                  ? 'Build raiders faster.'
                  : 'Build freighters faster.'}
              </div>
              {!data.keel && (
                <div>
                  Offer ends <Timestamp value={m.end} variant="subtle" />.
                </div>
              )}
              {!reviewing && m.yards.length > 1 && (
                <div
                  className={styles.planets}
                  role="group"
                  aria-label="Choose a planet"
                >
                  {m.yards.map((p) => (
                    <Button
                      key={p.planet}
                      variant="secondary"
                      aria-pressed={y.planet === p.planet}
                      disabled={busy}
                      onClick={() => {
                        select(p.planet)
                        setReview(undefined)
                      }}
                    >
                      <span>
                        {p.name} [{p.coordinates}]
                        <small>
                          Nanite {p.level} ·{' '}
                          {p.until
                            ? 'Busy'
                            : !p.fields
                              ? 'Full'
                              : p.ready
                                ? 'Ready'
                                : 'Unavailable'}
                        </small>
                      </span>
                    </Button>
                  ))}
                </div>
              )}
            </>
          )}
          <div className={styles.station} data-active={!!receipt}>
            <img src="/art/atlas/objects/nanite-factory-640.webp" alt="" />
          </div>
          <div className={styles.anchor} ref={anchor} tabIndex={-1}>
            <strong className={styles.location}>
              {y.name} [{y.coordinates}] · Nanite {y.level} → {y.level + 1}
            </strong>
            {receipt ? (
              <div role="status">
                Installed <Timestamp value={receipt.at} defaultView="local" />.
                {live
                  ? ' Current level ' + live.level + '.'
                  : ' You no longer own this planet.'}
              </div>
            ) : (
              <div>
                {y.fields} free {y.fields === 1 ? 'field' : 'fields'} ·{' '}
                {y.freight
                  ? y.freight.toLocaleString() + ' cargo space before fuel'
                  : 'No freighters in port'}
              </div>
            )}
            {(receipt || !reason) && hasStock(y.aid) && (
              <div>
                {receipt ? 'Crew delivered' : 'Starter supplies up to'}{' '}
                <Materials stock={y.aid} /> {receipt ? 'with the factory.' : ''}
              </div>
            )}
            {receipt && hasStock(y.aid) && (
              <div>Spend it before raiders take it.</div>
            )}
            {!receipt &&
              reason &&
              (typeof reason === 'string' ? (
                <strong>{reason}</strong>
              ) : (
                <div className={styles.busy}>
                  <strong>
                    Paid work runs until{' '}
                    <Timestamp value={reason.until} defaultView="local" />.
                  </strong>{' '}
                  Wait for construction and shipbuilding to finish or choose
                  another planet.
                </div>
              ))}
            {(!receipt || live) && (
              <Orders
                yard={y}
                installed={!!receipt}
                universe={universe}
                secondary={!!latest}
                free={receipt ? (live?.fields ?? 0) : y.fields}
              >
                {!receipt && !reviewing && !reason && !yardProblem && (
                  <>
                    {review && (
                      <span role="status">
                        The yard changed. Check the new terms.
                      </span>
                    )}
                    <Button
                      className={styles.review}
                      disabled={busy}
                      onClick={() => setReview(y.quote)}
                    >
                      <Hammer size={16} aria-hidden />
                      Review installation
                    </Button>
                  </>
                )}
              </Orders>
            )}
            {receipt && live && (
              <Link
                {...routeTarget(
                  universe,
                  'facilities',
                  y.planet,
                  'NaniteFactory',
                )}
              >
                Inspect factory
              </Link>
            )}
            {!receipt &&
              (yardProblem ||
                (reason ? (
                  <Link {...routeTarget(universe, 'facilities', y.planet)}>
                    Inspect Facilities
                  </Link>
                ) : reviewing ? (
                  <>
                    <div>
                      Spend one field on {y.name}. The crew supplies the factory
                      for free. New ships, defenses and buildings here finish
                      faster. Paid jobs and research stay unchanged.
                    </div>
                    <strong>
                      This is your only free level. You can’t transfer it.
                    </strong>
                    <div className={styles.buttons}>
                      <Button
                        disabled={busy}
                        onClick={() =>
                          act({
                            type: 'Mobilize',
                            planet: y.planet,
                            quote: y.quote,
                          })
                        }
                      >
                        <Factory size={16} aria-hidden />
                        {installing
                          ? 'Installing…'
                          : 'Install level ' + (y.level + 1) + ' here'}
                      </Button>
                      <Button
                        variant="secondary"
                        disabled={busy}
                        onClick={() => setReview(undefined)}
                      >
                        Go back
                      </Button>
                    </div>
                  </>
                ) : null))}
          </div>
        </div>
      </div>
    </MissionScene>
  )
}
