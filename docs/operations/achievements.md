# Seasonal achievement earning

Orbit installs the 208 [achievement definitions](../../rules/content/achievements.json) at startup. To earn from a fresh universe’s first action, run the achievement-capable release on every gameplay worker, then enable the universe’s exact epoch after creation and before admitting players. The operator CLI uses the server’s configured database.

```sh
orbit achievements enable --universe "$UNIVERSE_ID" --epoch "$EPOCH_ID"
```

The command is idempotent. A reset creates a new epoch and requires a new selection. Each successful gameplay transaction records the qualifying grants, their simulation time, evidence, catalog revision and achievement points. Each lasting profile can earn each achievement once per universe epoch, including across empire replacement. The resident, Accounts delivery and player notifications are separate features.

For an explicitly enabled season, an operator can reconcile one player’s current holdings, completed levels and alliance membership with the same predicates used during play.

```sh
orbit achievements reconcile --universe "$UNIVERSE_ID" --epoch "$EPOCH_ID" --player "$PLAYER_ID"
```

Reconciliation timestamps a new grant at observation time. Ships that have already been lost, abandoned planets, and buildings that have been demolished cannot be reconstructed from present holdings. Event achievements use private evidence captured during enabled play. The [condition notes](../../rules/content/achievement-conditions.md) specify the identities, ordering and time windows required for linked encounters.
