import { Timestamp } from '../../ui/timestamp'
import { useContext, useEffect, useState } from 'react'
import type { components } from '../../contracts'
import { AuthContext } from '../../shell/auth-context'
import { ScreenContext } from '../../shell/screen-context'
import { SessionContext } from '../../shell/session-context'
import { Button } from '../../ui/button'
import type { Binding } from '../../client-model/commands'
import { readBriefing } from '../salvage/actions'
import { MissionLink } from '../salvage/log-link'
import { mailCondition } from '../social/mail-problem'
import { ErrorDetails } from '../../ui/error-details'
import { Amounts, Deadlines } from './shared'
import {
  cutoff,
  cargoEffect,
  yardPlan,
  difference,
  needs,
  shift,
  has,
  forecast,
  type Yard,
  type Receipt,
} from './model'
import styles from './yard.module.css'
type S = components['schemas']

// The public name only narrows the read. Both IDs must match the installed
// site before showing a donation choice or changing the ordinary intent.
export function useYard(
  binding: Binding,
  target?: Pick<S['PublicBody4'], 'id' | 'owner' | 'name'>,
) {
  const { account, player, universe, epoch } = binding
  const auth = useContext(AuthContext)
  const csrf =
    auth?.runtime.status === 'authenticated' ? auth.runtime.session.csrf : ''
  const [attempt, retry] = useState(0)
  const id = target?.name === 'Keel Station' ? target.id : undefined
  const [data, set] = useState<{
    id: string
    epoch: string
    player: string
    yard?: Yard
    failure?: string
  }>()
  useEffect(() => {
    if (!id || !csrf) return
    let live = true
    let timer: ReturnType<typeof setTimeout>
    async function read() {
      try {
        const info = await readBriefing(
          { account, player, universe, epoch },
          csrf,
        )
        if (live && id) {
          set({ id, epoch, player, yard: info?.keel })
          if (info?.keel) timer = setTimeout(read, 30000)
        }
      } catch (e) {
        if (live && id) set({ id, epoch, player, failure: mailCondition(e) })
      }
    }
    void read()
    return () => {
      live = false
      clearTimeout(timer)
    }
  }, [account, player, universe, epoch, id, csrf, attempt])
  const current =
    data?.id === id && data?.epoch === epoch && data?.player === player
      ? data
      : undefined
  const yard = current?.yard
  return {
    yard:
      yard && yard.planet === id && yard.civilian === target?.owner
        ? yard
        : undefined,
    loading: !!id && !!csrf && !current,
    failure: current?.failure,
    retry: () => retry((a) => a + 1),
  }
}
export function KeelDispatch({
  read,
  defenses,
  change,
  at,
  hold,
}: {
  read: ReturnType<typeof useYard>
  defenses: boolean
  change?: (value: boolean) => void
  at?: number
  hold?: number
}) {
  const y = read.yard
  if (read.failure)
    return (
      <div className={styles.plan}>
        <span role="alert">
          We couldn’t check the dock. Refresh before sending cargo.
        </span>
        <div className={styles.line}>
          <Button
            type="button"
            size="small"
            variant="secondary"
            onClick={read.retry}
          >
            Retry
          </Button>
          <ErrorDetails
            report={[
              'S001_KEEL_DISPATCH',
              'Read the Keel Station bill',
              read.failure,
              'Build: ' + (import.meta.env.ORBIT_CLIENT_BUILD || 'development'),
            ].join('\n')}
          />
        </div>
      </div>
    )
  if (read.loading) return <span role="status">Checking the dock…</span>
  if (!y) return null
  const { hull, extra } = yardPlan(y)
  if (hold !== undefined)
    return (
      <div className={styles.plan}>
        {!y.friend ? (
          'Add the crew as a friend in the mission log before sending a Hold.'
        ) : hold === 0 ? (
          'Choose at least one hour to defend the dock.'
        ) : y.next_shift && at ? (
          <>
            Guard the dock until{' '}
            <Timestamp value={y.next_shift} defaultView="local" />.{' '}
            {at > y.next_shift
              ? 'This fleet arrives after the shift.'
              : at + hold * 3600000 <= y.next_shift
                ? 'Choose a longer Hold to cover the shift.'
                : 'This Hold covers the shift.'}
          </>
        ) : (
          'Ships on Hold fight alongside the crew. You can recall them from Fleets.'
        )}
        <Back />
      </div>
    )
  return (
    <section className={styles.plan} aria-label="Keel Station freight">
      {y.open && change ? (
        <>
          <div role="group" className={styles.line} aria-label="Donation">
            <Button
              type="button"
              size="small"
              variant={defenses ? 'secondary' : 'primary'}
              aria-pressed={!defenses}
              onClick={() => change(false)}
            >
              Ark construction
            </Button>
            <Button
              type="button"
              size="small"
              variant={defenses ? 'primary' : 'secondary'}
              aria-pressed={defenses}
              onClick={() => change(true)}
            >
              Station defenses
            </Button>
          </div>
          {defenses && (
            <strong>
              {y.quantity} Rocket Launchers ·{' '}
              {has(needs(y, true)) ? (
                <Amounts value={needs(y, true)} />
              ) : (
                'Fully supplied'
              )}
            </strong>
          )}
          {defenses ? (
            <span>
              {y.finishes_at ? (
                <>
                  Final unit due <Timestamp value={y.finishes_at} />.
                </>
              ) : (
                <>
                  If fully funded, the crew can finish{' '}
                  {at ? (
                    <>
                      around{' '}
                      <Timestamp value={at + y.duration} defaultView="local" />
                    </>
                  ) : (
                    'in about ' + Math.ceil(y.duration / 60000) + ' minutes'
                  )}
                  .
                </>
              )}{' '}
              This pays for defenses only.
            </span>
          ) : (
            <div className={styles.manifest}>
              <div>
                <strong>Hull first</strong>
                {has(hull) ? <Amounts value={hull} /> : 'Fully supplied'}
              </div>
              {y.ark && (
                <div>
                  <strong>Optional shields & fuel</strong>
                  {has(extra) ? <Amounts value={extra} /> : 'Fully supplied'}
                </div>
              )}
              <span>
                Raiders can steal cargo on the dock. Crews work every six hours
                and only install cargo that has waited at least three.
              </span>
            </div>
          )}
          {at && <Arrival at={at} defenses={defenses} />}
        </>
      ) : (
        <span>
          Freight is closed. Check the mission log to help defend the dock.
        </span>
      )}
      <Deadlines />
      <Back />
    </section>
  )
}
function Arrival({ at, defenses }: { at: number; defenses: boolean }) {
  const safe = shift(at)
  return (
    <span>
      Docking <Timestamp value={at} defaultView="local" />.{' '}
      {safe === null ? (
        'Too late for the final shift. All cargo will return.'
      ) : defenses ? (
        'Donations are exposed until the crew pays for the order.'
      ) : (
        <>
          Guard the shipment until{' '}
          <strong>
            <Timestamp value={safe} defaultView="local" />
          </strong>
          .
        </>
      )}
    </span>
  )
}
export function KeelReview({
  yard,
  intent,
  at,
}: {
  yard: Yard
  intent: S['FleetIntent4']
  at: number
}) {
  const { accepted, returned, remaining } = forecast(yard, intent, at)
  const effect =
    !intent.keel_defenses && has(accepted)
      ? cargoEffect(yard, accepted)
      : undefined
  return (
    <section className={styles.plan} aria-label="Donation review">
      <strong>
        {intent.keel_defenses ? 'Station defenses' : 'Ark construction'} · Keel
        Station
      </strong>
      <Arrival at={at} defenses={!!intent.keel_defenses} />
      {has(accepted) ? (
        <div>
          Expected donation <Amounts value={accepted} />
          {effect && (effect.completes || effect.bonus > 0) && (
            <div>
              If everything on dock survives the shifts, this shipment{' '}
              {effect.completes ? 'finishes the hull' : ''}
              {effect.completes && effect.bonus > 0 ? ' and ' : ''}
              {effect.bonus > 0
                ? 'adds ' + effect.bonus + ' points to the finished ship’s odds'
                : ''}
              .
            </div>
          )}
          {has(remaining) ? (
            <div>
              Still needed after docking <Amounts value={remaining} />
            </div>
          ) : intent.keel_defenses ? (
            <div>
              This would fund all {yard.quantity} Rocket Launchers. Final unit
              expected around{' '}
              <Timestamp value={at + yard.duration} defaultView="local" />.
            </div>
          ) : (
            <div>
              This would fill the last request. Protect the dock through the
              shift.
            </div>
          )}
        </div>
      ) : (
        <div>Edit the load to include supplies the crew still needs.</div>
      )}
      {has(returned) && (
        <div>
          Expected back <Amounts value={returned} />
        </div>
      )}
      <span>
        The crew keeps accepted cargo. Other deliveries and raids can change
        what’s needed.
      </span>
      <Deadlines />
    </section>
  )
}
function Back({ origin }: { origin?: string }) {
  const screen = useContext(ScreenContext)
  const session = useContext(SessionContext)
  const universe = screen?.universeName ?? session?.universeName
  const body = screen?.body?.id ?? origin
  return universe && body ? (
    <MissionLink universe={universe} origin={body} />
  ) : null
}
export function DockReceipt({
  at,
  receipt: r,
  origin,
}: {
  at: number
  receipt: Receipt
  origin?: string
}) {
  return (
    <section className={styles.plan}>
      <strong>
        Keel Station ·{' '}
        {r.purpose === 'ark' ? 'Ark construction' : 'Station defenses'}
      </strong>
      {has(r.accepted) ? (
        <div>
          Unloaded <Amounts value={r.accepted} />
        </div>
      ) : (
        <span>
          {at > cutoff ? (
            <>
              Your ships missed the last docking time{' '}
              <Timestamp value={cutoff} defaultView="local" />. The cargo stayed
              aboard.
            </>
          ) : (
            'The crew already had enough of these supplies. The cargo stayed aboard.'
          )}
        </span>
      )}
      {has(r.returned) && (
        <div>
          Sent back <Amounts value={r.returned} />
        </div>
      )}
      {r.used && has(r.used) && (
        <div>
          {r.purpose === 'ark' ? 'Installed' : 'Paid toward defenses'}{' '}
          <Amounts value={r.used} />
        </div>
      )}
      {r.used &&
        r.waiting &&
        has(difference(r.accepted, r.used, r.waiting)) && (
          <div>
            Stolen from the dock{' '}
            <Amounts value={difference(r.accepted, r.used, r.waiting)} />
          </div>
        )}
      {r.shift ? (
        <span>
          First eligible shift ·{' '}
          <Timestamp value={r.shift} defaultView="local" />.{' '}
          {r.waiting && has(r.waiting)
            ? 'Guard the dock until the crew installs your supplies.'
            : 'Only supplies that survive the shift can go into the hull.'}
        </span>
      ) : (
        r.waiting &&
        has(r.waiting) && (
          <span>
            The crew can spend these supplies on defenses once the battery is
            fully funded.
          </span>
        )
      )}
      <Back origin={origin} />
    </section>
  )
}
