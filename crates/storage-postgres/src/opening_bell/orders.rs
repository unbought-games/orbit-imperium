//! The NPC controller buys the same terms and submits the same bound pair as the game.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum BellOrder {
    Launch { intent: FleetIntent },
    Scan { planet: BodyId },
}
// Some missions annotate their quote with odds. The order needs only the
// accepted terms identity and the flight duration used for intercept timing.
#[derive(Deserialize)]
pub(super) struct QuotedFlight {
    pub(super) terms_hash: Hash,
    pub(super) duration_ms: i64,
}

impl PgStore {
    pub async fn opening_order(
        &self,
        u: UniverseId,
        e: Epoch,
        role: &str,
        source: Uuid,
        intent: BellOrder,
    ) -> Result<BoundReceipt> {
        let mut tx = self.begin_tx(&self.pool).await?;
        if role == "civilian" {
            return Err("the civilian queue only accepts funded batteries".into());
        }
        let b = actor(&mut tx, u, e, role).await?;
        authorize_order(&mut tx, b, role).await?;
        let saved:Option<(String,Value,Value)>=sqlx::query_as("SELECT role,intent,envelope FROM s001_bell_orders WHERE (universe,epoch,source)=($1,$2,$3)")
            .bind(u.0).bind(e.0).bind(source).fetch_optional(&mut *tx).await?;
        let now = crate::ordering::now(&mut tx).await?;
        let bell = BodyId(
            sqlx::query_scalar("SELECT bell FROM s001_opening_bell WHERE (universe,epoch)=($1,$2)")
                .bind(u.0)
                .bind(e.0)
                .fetch_one(&mut *tx)
                .await?,
        );
        tx.commit().await?;
        let request = serde_json::to_value(&intent)?;
        let pair: ForegroundAction = if let Some((r, previous, pair)) = saved {
            if r != role || previous != request {
                return Err("order source already used for another intent".into());
            }
            serde_json::from_value(pair)?
        } else {
            let (origin, action) = match intent {
                BellOrder::Launch { intent } => {
                    let terms = self.opening_quote(b, &intent).await?;
                    (
                        intent.origin,
                        WorldAction::LaunchFleet {
                            intent,
                            expected_terms_hash: terms.terms_hash,
                        },
                    )
                }
                BellOrder::Scan { planet } if role == "recruiter" => (
                    bell,
                    WorldAction::ScanPlanet {
                        source_moon: bell,
                        target_planet: planet,
                    },
                ),
                _ => return Err("only the recruiter operates the Bell".into()),
            };
            let id =
                uuid::Builder::from_unix_timestamp_millis(now as u64, &rand::random()).into_uuid();
            let envelope = |id, action| CommandEnvelopeV4 {
                protocol: 4,
                binding: b,
                command_id: CommandId(id),
                command: CommandDto3::Progression(Command::World { action }),
            };
            let proposed = ForegroundAction {
                gameplay: envelope(id, action),
                presence: envelope(
                    paired_presence_id(id),
                    WorldAction::RecordForegroundPresence {
                        body: Some(origin),
                        cause: PresenceCause::GameplayGesture,
                        paired_command_id: Some(CommandId(id)),
                    },
                ),
            };
            let mut tx = self.begin_tx(&self.pool).await?;
            authorize_order(&mut tx, b, role).await?;
            let encoded:Value=sqlx::query_scalar("INSERT INTO s001_bell_orders(universe,epoch,source,role,intent,envelope) VALUES($1,$2,$3,$4,$5,$6)
                ON CONFLICT(universe,epoch,source) DO UPDATE SET source=EXCLUDED.source
                WHERE s001_bell_orders.intent=EXCLUDED.intent AND s001_bell_orders.role=EXCLUDED.role RETURNING envelope")
                .bind(u.0).bind(e.0).bind(source).bind(role).bind(request).bind(sqlx::types::Json(&proposed)).fetch_one(&mut *tx).await?;
            tx.commit().await?;
            serde_json::from_value(encoded)?
        };
        let service = GameService::new(self.clone());
        match service
            .bound_receipt(principal(b), b, pair.gameplay.command_id)
            .await
        {
            Ok(receipt) => Ok(receipt),
            Err(ServiceError::NotFound) => Ok(self
                .admit_pair_inner(pair, false, Some((role, source)))
                .await?),
            Err(error) => Err(error.into()),
        }
    }
    pub(super) async fn opening_quote(
        &self,
        b: Binding,
        intent: &FleetIntent,
    ) -> Result<QuotedFlight> {
        let query = WorldQuery {
            context: context(b),
            query: WorldQueryKind::FleetQuote {
                intent: intent.clone(),
            },
        };
        let snapshot = GameService::new(self.clone())
            .world_query(principal(b), query)
            .await?;
        Ok(serde_json::from_value(snapshot.facts.data)?)
    }
}
