import { ConfirmationButton } from '../../ui/confirmation-button'
import type { AllianceAction } from '../../client-model/alliances'
import type { Run } from './shared'
import { warOpponent, type AllianceWar, type WarParty } from './war-model'
import styles from './wars.module.css'

function WarButton({
  label,
  review,
  action,
  run,
  busy,
  destructive = false,
  secondary = false,
}: {
  label: string
  review: string
  action: AllianceAction
  run: Run
  busy: boolean
  destructive?: boolean
  secondary?: boolean
}) {
  return (
    <ConfirmationButton
      size="small"
      variant={secondary ? 'ghost' : 'secondary'}
      disabled={busy}
      dialogTitle={`${label}?`}
      review={<p>{review}</p>}
      cancelLabel="Cancel"
      confirmLabel={label}
      confirmVariant={destructive ? 'destructive' : 'primary'}
      onConfirm={() => void run(action)}
    >
      {label}
    </ConfirmationButton>
  )
}
export function DeclareWar({
  alliance,
  opponent,
  run,
  busy,
}: {
  alliance: string
  opponent: WarParty
  run: Run
  busy: boolean
}) {
  return (
    <WarButton
      label="Declare war"
      destructive
      review={`Give ${opponent.name} 24 hours’ public notice. Members of both alliances will receive a circular. Once the war begins, attacks between your alliances are exempt from bashing for up to 14 days.`}
      action={{ type: 'DeclareWar', alliance, opponent: opponent.id }}
      run={run}
      busy={busy}
    />
  )
}
export function WarActions({
  war,
  alliance,
  run,
  busy,
}: {
  war: AllianceWar
  alliance: string
  run: Run
  busy: boolean
}) {
  const against = warOpponent(war, alliance).name
  const party = { alliance, war: war.id }
  return (
    <div className={styles.actions}>
      {!war.peace_offered_by ? (
        <WarButton
          label="Offer peace"
          review={`Offer peace to ${against}. The war continues until they accept or it ends another way.`}
          action={{ type: 'OfferPeace', ...party }}
          run={run}
          busy={busy}
        />
      ) : (
        war.peace_offered_by !== alliance && (
          <>
            <WarButton
              label="Accept peace"
              review={`End the war with ${against} immediately. A seven-day truce begins. Wartime fleets already in flight keep their exemption for up to 24 hours.`}
              action={{ type: 'AcceptPeace', ...party }}
              run={run}
              busy={busy}
            />
            <WarButton
              label="Decline peace"
              secondary
              review={`Decline the offer from ${against}. The war will continue.`}
              action={{ type: 'DeclinePeace', ...party }}
              run={run}
              busy={busy}
            />
          </>
        )
      )}
      <WarButton
        label="Surrender"
        secondary
        destructive
        review={`Record your alliance’s surrender to ${against} and end the war immediately. A seven-day truce begins. Wartime fleets already in flight keep their exemption for up to 24 hours.`}
        action={{ type: 'SurrenderWar', ...party }}
        run={run}
        busy={busy}
      />
    </div>
  )
}
