use super::*;

impl PgStore {
    pub(super) async fn keel_crew(&self, u: UniverseId, e: Epoch) -> Result<(), WorldEditError> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let crew = s001::civilian(u, e);
        let Some(row)=sqlx::query("SELECT k.planet,m.account,k.batch,k.sponsored,k.battery
            FROM s001_keel_stock k JOIN universe_memberships m ON (m.universe,m.player)=(k.universe,k.civilian)
            WHERE (k.universe,k.epoch,k.civilian)=($1,$2,$3) AND k.visible AND NOT k.paused")
            .bind(u.0).bind(e.0).bind(crew.0).fetch_optional(&mut *tx).await? else{return Ok(())};
        let b = Binding {
            universe: u,
            epoch: e,
            player: crew,
            account: AccountId(row.get("account")),
        };
        crate::social::lock(&mut tx, b).await?;
        let requests: Vec<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT requested_by,request FROM friend_relationships
            WHERE (universe,epoch)=($1,$2) AND $3 IN(player_low,player_high) AND requested_by<>$3
            AND accepted_at IS NULL ORDER BY requested_at,request LIMIT 32",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(crew.0)
        .fetch_all(&mut *tx)
        .await?;
        let at = now(&mut tx).await?;
        for (other, request) in requests {
            let action = SocialAction::AcceptFriend {
                player: PlayerId(other),
                request,
            };
            crate::social::commands::apply(&mut tx, b, &action, at).await?;
            crate::social::invalidate_social(&mut tx, b, &action, None).await?;
        }
        tx.commit().await?;
        if row.get::<Option<Uuid>, _>("batch").is_some()
            || amounts(&row.get("battery")) != amounts(&row.get("sponsored"))
        {
            return Ok(());
        }
        let body = BodyId(row.get("planet"));
        let item = ManufacturedItem::Defense(DefenseId::RocketLauncher);
        let quantity = s001::BATTERY;
        let snap = self.bound_world(b).await?.facts.0;
        let terms = quote(
            &snap.state,
            Actor::Player(crew),
            &QuoteRequest::Manufacture {
                body,
                item,
                quantity,
            },
            snap.at,
            &snap.rules,
        )?;
        let id = uuid::Builder::from_unix_timestamp_millis(at as u64, &rand::random()).into_uuid();
        let envelope = |id, command| CommandEnvelopeV4 {
            protocol: 4,
            binding: b,
            command_id: CommandId(id),
            command: CommandDto3::Progression(command),
        };
        let pair = ForegroundAction {
            gameplay: envelope(
                id,
                Command::StartManufacture {
                    body,
                    item,
                    quantity,
                    expected_terms_hash: terms.terms_hash,
                },
            ),
            presence: envelope(
                paired_presence_id(id),
                Command::World {
                    action: WorldAction::RecordForegroundPresence {
                        body: Some(body),
                        cause: PresenceCause::GameplayGesture,
                        paired_command_id: Some(CommandId(id)),
                    },
                },
            ),
        };
        self.admit_pair_inner(pair, false, Some(("civilian", id)))
            .await?;
        Ok(())
    }
}

// One pending purchase at most under the schedule lock. A raid between
// admission and payment invalidates the order in the engine, allowing a
// fresh purchase when the published amount has been restored.
pub(crate) async fn authorize(tx: &mut Tx<'_>, b: Binding) -> Result<(), StoreError> {
    sqlx::query(
        "SELECT 1 FROM s001_keel_schedule WHERE (universe,epoch)=($1,$2) AND NOT paused FOR UPDATE",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)?
    .ok_or(StoreError::Conflict)?;
    let ready:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM s001_keel_stock WHERE (universe,epoch,civilian)=($1,$2,$3)
        AND batch IS NULL AND visible AND NOT EXISTS(SELECT FROM commands WHERE universe=$1 AND actor=$3 AND NOT done))")
        .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).fetch_one(&mut **tx).await.map_err(db_error)?;
    ready.then_some(()).ok_or(StoreError::Conflict)
}

pub(crate) async fn purchase(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    c: &ChangeSet,
) -> Result<(), StoreError> {
    if !matches!(i.payload, Input::Command(Command::StartManufacture { .. }))
        || i.actor != Actor::Player(s001::civilian(i.universe, i.epoch))
    {
        return Ok(());
    }
    let batch = c
        .manufacturing_batches
        .first()
        .ok_or(StoreError::CorruptData)?;
    let n=sqlx::query("UPDATE s001_keel SET batch=$3,finishes_at=$4 WHERE (universe,epoch)=($1,$2) AND batch IS NULL")
        .bind(i.universe.0).bind(i.epoch.0).bind(batch.id.0).bind(batch.final_due_at).execute(&mut **tx).await.map_err(db_error)?;
    if n.rows_affected() != 1 {
        return Err(StoreError::Conflict);
    }
    sqlx::query("WITH spent AS (UPDATE s001_keel_lots l SET installed=waiting,waiting=0 FROM s001_keel_deliveries d
        WHERE l.fleet=d.fleet AND (d.universe,d.epoch,d.purpose)=($1,$2,'defenses') AND l.waiting>0
        RETURNING d.fleet,d.player,l.resource,l.installed)
        SELECT s001_keel_record($1,$2,fleet,player,'keel.sponsor',$3,$4,jsonb_object_agg(resource,installed)) FROM spent GROUP BY fleet,player")
        .bind(i.universe.0).bind(i.epoch.0).bind(i.at).bind(batch.id.0).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}
