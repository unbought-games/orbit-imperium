use super::*;

impl PgStore {
    pub(super) async fn pilot_order(&self, b: Binding, duty: &str) -> Result<()> {
        let (u, e, p) = (b.universe.0, b.epoch.0, b.player.0);
        let Some((source,saved)):Option<(Uuid,Option<Value>)>=sqlx::query_as("SELECT r.source,r.envelope FROM s001_recruits r
            WHERE (r.universe,r.epoch,r.player)=($1,$2,$3) AND r.joined_at IS NOT NULL AND r.fleet IS NULL AND NOT rejected")
            .bind(u).bind(e).bind(p).fetch_optional(&self.pool).await? else{return Ok(())};
        let envelope: CommandEnvelopeV4 = if let Some(value) = saved {
            serde_json::from_value(value)?
        } else {
            let Some(intent) = self.pilot_intent(b, duty).await? else {
                return Ok(());
            };
            let terms = self.opening_quote(b, &intent).await?;
            let mut tx = self.begin_tx(&self.pool).await?;
            if !active(&mut tx, b).await? {
                return Ok(());
            }
            let command = CommandEnvelopeV4 {
                protocol: 4,
                binding: b,
                command_id: CommandId(command_id(&mut tx).await?),
                command: CommandDto3::Progression(Command::World {
                    action: WorldAction::LaunchFleet {
                        intent,
                        expected_terms_hash: terms.terms_hash,
                    },
                }),
            };
            let value:Value=sqlx::query_scalar("UPDATE s001_recruits SET envelope=coalesce(envelope,$2) WHERE source=$1 RETURNING envelope")
                .bind(source).bind(sqlx::types::Json(command)).fetch_one(&mut *tx).await?;
            tx.commit().await?;
            serde_json::from_value(value)?
        };
        let principal = Principal {
            universe: b.universe,
            player: b.player,
            account: b.account,
        };
        let receipt = match GameService::new(self.clone())
            .bound_receipt(principal, b, envelope.command_id)
            .await
        {
            Ok(saved) => saved,
            Err(ServiceError::NotFound) => {
                self.admit_pair_inner(machine_action(envelope)?, true, Some(("recruit", source)))
                    .await?
            }
            Err(error) => return Err(error.into()),
        };
        let fleet = match receipt.status {
            ReceiptStatus::Pending => return Ok(()),
            ReceiptStatus::Rejected { .. } => None,
            ReceiptStatus::Committed { result_ids, .. } => Some(
                result_ids
                    .first()
                    .ok_or("missing recruit fleet")?
                    .parse::<Uuid>()?,
            ),
        };
        sqlx::query("UPDATE s001_recruits SET fleet=$2,rejected=$2 IS NULL WHERE source=$1 AND fleet IS NULL")
            .bind(source).bind(fleet).execute(&self.pool).await?;
        Ok(())
    }

    async fn pilot_intent(&self, b: Binding, duty: &str) -> Result<Option<FleetIntent>> {
        let fuel = duty == "fuel";
        let row=sqlx::query("SELECT b.id AS origin,v.recruiter,i.item->>'id' AS ship,i.count,
            CASE WHEN $4 THEN v.vigil ELSE (SELECT st.body FROM s001_salvage_stations st JOIN bodies d
                ON (d.universe,d.id,d.owner)=($1,st.body,v.recruiter) WHERE (st.universe,st.epoch)=($1,$2) ORDER BY d.id LIMIT 1) END AS target
            FROM s001_opening_bell v JOIN alliance_memberships m USING(universe,epoch,alliance)
            JOIN bodies b ON (b.universe,b.owner)=(v.universe,m.player) JOIN inventories i ON (i.body,i.owner)=(b.id,b.owner)
            WHERE (v.universe,v.epoch,m.player)=($1,$2,$3) AND b.kind='Planet' AND i.count>0 AND i.item->>'kind'='Ship'
            AND CASE WHEN $4 THEN i.item->>'id' IN ('SmallCargo','LargeCargo') ELSE i.item->>'id' IN ('Cruiser','Battleship','HeavyFighter','LightFighter') END
            ORDER BY (b.amounts->>'deuterium')::bigint DESC,i.item->>'id'='Cruiser' DESC,b.id,i.item LIMIT 1")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(fuel).fetch_optional(&self.pool).await?;
        let Some(row) = row else { return Ok(None) };
        let Some(target) = row.try_get::<Option<Uuid>, _>("target")? else {
            return Ok(None);
        };
        Ok(Some(FleetIntent {
            origin: BodyId(row.try_get("origin")?),
            destination: MissionDestination::Body {
                id: BodyId(target),
                expected_kind: BodyKind::Planet,
                expected_owner: PlayerId(row.try_get("recruiter")?),
            },
            ships: vec![ManifestStack {
                owner: b.player,
                ship_type: serde_json::from_value(json!(row.try_get::<String, _>("ship")?))?,
                count: if fuel {
                    1
                } else {
                    row.try_get::<i64, _>("count")?.min(2)
                },
            }],
            mission: if fuel {
                Mission::Transport
            } else {
                Mission::Hold
            },
            keel_defenses: false,
            hold_hours: (!fuel).then_some(8),
            cargo: Resources {
                deuterium: if fuel { 2000 * SCALE } else { 0 },
                ..Default::default()
            },
            speed_percent: 100,
            cargo_fill: None,
            attack_group: None,
        }))
    }
}

pub(crate) async fn check_order(
    tx: &mut Tx<'_>,
    b: Binding,
    source: Uuid,
    pair: &ForegroundAction,
) -> std::result::Result<(), StoreError> {
    crate::holding::lock(tx, b.universe, b.epoch).await?;
    if !active(tx, b).await? {
        return Err(StoreError::Conflict);
    }
    let ok:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM s001_recruits r JOIN s001_opening_bell v USING(universe,epoch)
        JOIN alliance_memberships m ON (m.universe,m.epoch,m.player,m.alliance)=(r.universe,r.epoch,r.player,v.alliance)
        JOIN bot_participation bp ON (bp.universe,bp.player)=(r.universe,r.player)
        WHERE (r.universe,r.epoch,r.player,r.source)=($1,$2,$3,$4) AND bp.retired_at IS NULL
        AND r.envelope=$5 AND r.joined_at IS NOT NULL AND NOT r.rejected AND r.fleet IS NULL)")
        .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(source).bind(sqlx::types::Json(&pair.gameplay))
        .fetch_one(&mut **tx).await.map_err(db_error)?;
    ok.then_some(()).ok_or(StoreError::Conflict)
}
