# Andromeda referendum and season closeout

Migration 0088 adds empty tables. It neither opens a vote nor changes earlier
chapters. Inspect the deployed season image in the operator environment under
the production change lock. Confirm the universe, epoch, both actors, salvage
beat and earlier chapter schedules against the release record. Use
`orbit referendum status "$U" "$E"` for aggregate progress. Preserve any
existing start and investigate a stopped schedule before taking action.

The five-second worker processes the 72-hour mandate and, only for a strict
council majority of votes cast, the following 24-hour resolution. The roll
accepts eligible humans until mandate close. Abstention preserves a share.
The council delivers automatically, with freight winning a tied or empty
resolution. Otherwise each eligible account can claim once. Delivery uses
the first planet in coordinate order. A disabled Global room or a blocked
letter must never trigger a manual resend or grant.

## Season closeout checklist

- Check the actual phase, schedule, eligible shares and deliveries. In the
  independent branch, the resolution deadline does **not** close claims.
  Include the claim window in the approved season shutdown plan. Keep claims
  available until that boundary.
- Before retiring the season worker, reconcile committed claims still awaiting
  delivery or remaining council deliveries. Unclaimed independent shares are
  distinct from pending deliveries. Preserve the epoch, history and receipts.
  Keep ballots and correspondence out of the closeout report.
- Verify the season shutdown closes new actions and retains history. Do not
  advance the opening clock or issue replacement ships to finish closeout.

For a serious malfunction, `orbit referendum stop "$U" "$E"` pauses voting,
claims, dispatches and delivery. Verify `schedule.stopped` and record the
cause. Deadlines keep running. Do not resume automatically.
