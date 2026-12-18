use super::*;

// Before a later encounter takes its snapshot, process earlier shifts even
// when the campaign worker has been offline. A contact AT the shift still
// precedes installation. Serial claims cover all earlier inputs. In scoped
// mode the civilian player scope orders every contact at the yard.
impl PgStore {
    pub(crate) async fn before_keel_event(&self, i: &OrderedInput) -> Result<(), StoreError> {
        if matches!(
            i.payload,
            Input::Event(
                ScheduledEvent::FleetLegDue {
                    expected_leg: MissionLeg::Outbound,
                    ..
                } | ScheduledEvent::AttackGroupDue { .. }
            )
        ) {
            self.keel_shifts(i.universe, i.epoch, i.at).await?;
        }
        Ok(())
    }
    pub async fn keel_shifts(
        &self,
        u: UniverseId,
        e: Epoch,
        before: i64,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin_unlocked(self.worker_pool()?).await?;
        let until = now(&mut tx).await?.min(before);
        if !sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT FROM s001_keel_deliveries d JOIN s001_keel_lots USING(fleet)
            WHERE (universe,epoch)=($1,$2) AND shift_ms<$3 AND waiting>0)",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(until)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?
        {
            return Ok(());
        }
        crate::pools::world_edit_gate(&mut tx, true).await?;
        let crew = s001::civilian(u, e);
        let key =
            serde_json::to_string(&ScopeKey::Player(crew)).map_err(|_| StoreError::CorruptData)?;
        let pending:Option<i64>=sqlx::query_scalar("SELECT min(p.at_ms) FROM pending_inputs p JOIN universe_runtime r USING(universe)
            WHERE p.universe=$1 AND p.at_ms<$2 AND (r.executor_mode<>'scoped' OR EXISTS(
            SELECT FROM input_scopes s WHERE (s.universe,s.input_id,s.scope_key)=(p.universe,p.input_id,$3)))")
            .bind(u.0).bind(until).bind(key).fetch_one(&mut *tx).await.map_err(db_error)?;
        let Some(row) = sqlx::query(
            "SELECT k.planet,k.bill,k.installed,m.account FROM s001_keel_stock k
            JOIN universes u ON (u.id,u.epoch)=(k.universe,k.epoch)
            JOIN universe_memberships m ON (m.universe,m.player)=(k.universe,k.civilian)
            WHERE (k.universe,k.epoch,k.civilian)=($1,$2,$3) AND k.next_shift<$4",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(crew.0)
        .bind(pending.unwrap_or(until))
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?
        else {
            return Ok(());
        };
        let planet = row.get::<Uuid, _>("planet");
        let sender = Binding {
            universe: u,
            epoch: e,
            account: AccountId(row.get("account")),
            player: crew,
        };
        let mut needed = amounts(&row.get("bill")).crystal - amounts(&row.get("installed")).crystal;
        let mut debit = Resources::default();
        let rows = sqlx::query(
            "WITH paid AS (
            UPDATE s001_keel_lots l SET installed=waiting,waiting=0 FROM s001_keel_deliveries d
            WHERE d.fleet=l.fleet AND (d.universe,d.epoch)=($1,$2) AND d.shift_ms<$3 AND l.waiting>0
            RETURNING d.fleet,d.at_ms,d.shift_ms,d.player,l.resource,l.installed)
            SELECT fleet,player,shift_ms,jsonb_object_agg(resource,installed) used FROM paid
            GROUP BY shift_ms,at_ms,fleet,player ORDER BY shift_ms,at_ms,fleet",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(pending.unwrap_or(until))
        .fetch_all(&mut *tx)
        .await
        .map_err(db_error)?;
        for paid in rows {
            let fleet: Uuid = paid.get("fleet");
            let player: Uuid = paid.get("player");
            let shift: i64 = paid.get("shift_ms");
            let used = amounts(&paid.get("used"));
            needed -= used.crystal;
            let lights = needed <= 0 && needed + used.crystal > 0;
            debit.metal += used.metal;
            debit.crystal += used.crystal;
            debit.deuterium += used.deuterium;
            sqlx::query("SELECT s001_keel_record($1,$2,$3,$4,'keel.install',$5,$6,$7)")
                .bind(u.0)
                .bind(e.0)
                .bind(fleet)
                .bind(player)
                .bind(shift)
                .bind(planet)
                .bind(json!({"installed":used,"lights":lights}))
                .execute(&mut *tx)
                .await
                .map_err(db_error)?;
            if lights {
                crate::social::lock(&mut tx, sender).await?;
                if !crate::social::blocked(&mut tx,sender,PlayerId(player)).await? &&
                    sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT FROM universe_memberships WHERE universe=$1 AND player=$2)").bind(u.0).bind(player).fetch_one(&mut *tx).await.map_err(db_error)?{
                    let hour=shift/3_600_000%24;
                    let msg=SocialAction::Send{player:PlayerId(player),body:format!("Your {} crystal went into the pressure hull on my {hour:02}:00 UTC shift. I was underneath her when the lights came on. For the first time I could see the other end. — Keel Station foreman",used.crystal)};
                    let id=crate::social::commands::apply(&mut tx,sender,&msg,shift).await?;
                    crate::social::invalidate_social(&mut tx,sender,&msg,id).await?;
                }
            }
        }
        let changed=sqlx::query("UPDATE bodies SET revision=revision+1,amounts=jsonb_build_object(
            'metal',(amounts->>'metal')::bigint-$3,'crystal',(amounts->>'crystal')::bigint-$4,
            'deuterium',(amounts->>'deuterium')::bigint-$5) WHERE universe=$1 AND id=$2
            AND (amounts->>'metal')::bigint>=$3 AND (amounts->>'crystal')::bigint>=$4 AND (amounts->>'deuterium')::bigint>=$5")
            .bind(u.0).bind(planet).bind(debit.metal*SCALE).bind(debit.crystal*SCALE).bind(debit.deuterium*SCALE)
            .execute(&mut *tx).await.map_err(db_error)?;
        if changed.rows_affected() != 1 {
            return Err(StoreError::CorruptData);
        }
        tx.commit().await.map_err(db_error)
    }
}
