//! Alliance commands serialize only the social subsystem, independently of gameplay.
//! The transaction rechecks the live universe binding and commits source facts and
//! retry receipts together. Read transactions never admit presence/game commands.
use crate::{
    PgStore, db_error,
    ordering::{Tx, now},
};
use orbit_application::*;
use orbit_engine::alliances::{AllianceError, AllianceState, StateApplication, StateMember};
use sqlx::{Row, postgres::PgRow};
use uuid::Uuid;
pub(crate) mod invalidation;
pub(crate) mod persistence;
mod reads;
pub(crate) mod wars;
use persistence::*;

fn domain_error(error: AllianceError) -> StoreError {
    match error {
        AllianceError::NotFound | AllianceError::Forbidden => StoreError::NotFound,
        AllianceError::InvalidInput(_) | AllianceError::Conflict(_) => StoreError::Conflict,
    }
}
impl PgStore {
    pub(crate) async fn commit_alliance(
        &self,
        q: AllianceCommandRequest,
    ) -> Result<AllianceCommandResult, StoreError> {
        let b = q.context.binding;
        let mut tx = self.begin_tx(self.admission_pool()?).await?;
        // Shared universe lock excludes reset/epoch replacement for the whole write.
        sqlx::query("SELECT id FROM universes WHERE id=$1 FOR SHARE")
            .bind(b.universe.0)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?
            .ok_or(StoreError::NotFound)?;
        // Scope one serialization lock to this subsystem. Every competing accept,
        // join/create, role edit and pin limit sees the previous committed state.
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 19))")
            .bind(format!("alliances:{}:{}", b.universe, b.epoch))
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        crate::binding::check_read(&mut tx, b).await?;
        let intent=orbit_engine::hash(&serde_json::json!({"binding":b,"command_id":q.command_id,"action":q.action,"expected_revision":q.expected_revision})).0;
        let existing=sqlx::query("SELECT intent_hash,result FROM alliance_command_receipts WHERE universe=$1 AND epoch=$2 AND account=$3 AND player=$4 AND command_id=$5")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.account.0).bind(b.player.0).bind(q.command_id).fetch_optional(&mut *tx).await.map_err(db_error)?;
        crate::command_window::check(&mut tx, q.command_id).await?;
        if let Some(row) = existing {
            if row.try_get::<String, _>("intent_hash").map_err(db_error)? != intent {
                return Err(StoreError::Conflict);
            }
            return Ok(row
                .try_get::<sqlx::types::Json<AllianceCommandResult>, _>("result")
                .map_err(db_error)?
                .0);
        }
        crate::binding::require_gameplay(&mut tx, b.universe, b.player).await?;
        crate::bots::charge(&mut tx, b, "alliance", q.command_id, true).await?;
        let at = now(&mut tx).await?;
        let gaining_leadership = match &q.action {
            AllianceAction::Create { .. } => Some(b.player),
            AllianceAction::Transfer { player, .. } => Some(*player),
            _ => None,
        };
        if let Some(player) = gaining_leadership {
            let data: serde_json::Value =
                sqlx::query_scalar("SELECT data FROM player_policies WHERE universe=$1 AND id=$2")
                    .bind(b.universe.0)
                    .bind(player.0)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(db_error)?;
            let policy: orbit_engine::PlayerPolicy = crate::ordering::decode_supported(data)?;
            if policy.deletion_pending(at) {
                return Err(StoreError::Conflict);
            }
        }
        let joining = matches!(
            &q.action,
            AllianceAction::Create { .. }
                | AllianceAction::Join { .. }
                | AllianceAction::Apply { .. }
        );
        if joining && membership(&mut tx, b, b.player).await?.is_some() {
            return Err(StoreError::Conflict);
        }
        if matches!(&q.action, AllianceAction::Apply { .. }) {
            let count:i64=sqlx::query_scalar("SELECT count(*) FROM alliance_applications WHERE universe=$1 AND epoch=$2 AND player=$3").bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).fetch_one(&mut *tx).await.map_err(db_error)?;
            if count >= 5 {
                return Err(StoreError::Conflict);
            }
        }
        let (mut state, previous) = if let AllianceAction::Create { name, tag } = &q.action {
            if q.expected_revision.is_some() {
                return Err(StoreError::Conflict);
            }
            let state = AllianceState::create(
                Uuid::new_v4(),
                b.player,
                name.clone(),
                tag.clone(),
                at,
                [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()],
            )
            .map_err(domain_error)?;
            (state, None)
        } else {
            let id=match &q.action {
                AllianceAction::Withdraw{application}=> sqlx::query_scalar("SELECT alliance FROM alliance_applications WHERE id=$1 AND universe=$2 AND epoch=$3 AND player=$4").bind(application).bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).fetch_optional(&mut *tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?,
                _=>q.action.alliance_id().ok_or(StoreError::NotFound)?,
            };
            let state = load(&mut tx, b.universe, b.epoch, id).await?;
            if let Some(revision) = q.expected_revision {
                if revision != state.revision {
                    return Err(StoreError::Conflict);
                }
            } else if !matches!(
                &q.action,
                AllianceAction::Join { .. }
                    | AllianceAction::Apply { .. }
                    | AllianceAction::Withdraw { .. }
            ) {
                return Err(StoreError::Conflict);
            }
            if let AllianceAction::Accept { application, .. } = &q.action {
                let player = state
                    .applications
                    .iter()
                    .find(|a| a.id == *application)
                    .ok_or(StoreError::NotFound)?
                    .player;
                if membership(&mut tx, b, player).await?.is_some() {
                    return Err(StoreError::Conflict);
                }
            }
            (state.clone(), Some(state))
        };
        let effect = if previous.is_some() {
            Some(
                state
                    .execute(b.player, &q.action, at, Uuid::new_v4())
                    .map_err(domain_error)?,
            )
        } else {
            None
        };
        if matches!(q.action, AllianceAction::SavePresentation { .. }) {
            crate::alliance_presentation::validate_media(&mut tx, state.id, &state.presentation)
                .await?;
        }
        let disbanded = effect.as_ref().is_some_and(|e| e.disbanded);
        let joined = effect
            .as_ref()
            .and_then(|e| e.joined)
            .or_else(|| previous.is_none().then_some(b.player));
        let chat_viewers = history(
            &mut tx,
            b,
            previous.as_ref(),
            (!disbanded).then_some(&state),
            at,
            q.command_id,
            match &q.action {
                AllianceAction::Kick { player, .. } => Some(*player),
                _ => None,
            },
        )
        .await?;
        let war_viewers = if disbanded {
            wars::disband(&mut tx, b, state.id, at).await?
        } else {
            wars::command(&mut tx, b, &state, &q.action, at, self.newspaper_enabled).await?
        };
        let mut changed_viewers;
        if disbanded {
            let recipients: Vec<Uuid> = sqlx::query_scalar(
                "SELECT DISTINCT unnest(notified_reviewers) FROM alliance_applications WHERE alliance=$1"
            ).bind(state.id).fetch_all(&mut *tx).await.map_err(db_error)?;
            changed_viewers = recipients.into_iter().map(PlayerId).collect();
            sqlx::query("DELETE FROM alliances WHERE id=$1 AND universe=$2 AND epoch=$3")
                .bind(state.id)
                .bind(b.universe.0)
                .bind(b.epoch.0)
                .execute(&mut *tx)
                .await
                .map_err(db_error)?;
        } else {
            changed_viewers = save(&mut tx, b, &state).await?;
            if matches!(q.action, AllianceAction::SavePresentation { .. }) {
                crate::alliance_presentation::save(&mut tx, state.id, &state.presentation).await?;
            }
        }
        changed_viewers.extend(war_viewers);
        if let Some(player) = effect.as_ref().and_then(|e| e.joined.or(e.left)) {
            changed_viewers
                .extend(wars::membership_viewers(&mut tx, b, state.id, player, at).await?);
        }
        if let Some(player) = joined {
            let members: Vec<_> = state.members.iter().map(|m| m.player).collect();
            crate::achievements::earning::alliance_join(
                &mut tx, b.universe, b.epoch, at, &members, state.id,
            )
            .await?;
            // Withdrawal affects other alliances' revisions, so an administrator
            // cannot later accept an application from a stale private view.
            changed_viewers
                .extend(withdraw_applications(&mut tx, b, player, Some(state.id)).await?);
        }
        let result = AllianceCommandResult {
            command_id: q.command_id,
            alliance: (!disbanded).then_some(state.id),
            revision: (!disbanded).then_some(state.revision),
        };
        sqlx::query("INSERT INTO alliance_command_receipts(universe,epoch,account,player,command_id,intent_hash,result) VALUES($1,$2,$3,$4,$5,$6,$7)")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.account.0).bind(b.player.0).bind(q.command_id).bind(intent).bind(sqlx::types::Json(&result)).execute(&mut *tx).await.map_err(db_error)?;
        // Only roster or leadership changes can alter the dependencies of an
        // admitted empire-deletion check.
        if joined.is_some()
            || disbanded
            || effect.as_ref().is_some_and(|e| e.left.is_some())
            || previous
                .as_ref()
                .is_some_and(|old| old.leader != state.leader)
        {
            let mut affected: std::collections::BTreeSet<_> =
                state.members.iter().map(|m| m.player).collect();
            affected.insert(b.player);
            if let Some(old) = &previous {
                affected.extend(old.members.iter().map(|m| m.player));
            }
            crate::empire_deletion::refresh_checks(
                &mut tx,
                b.universe,
                &affected,
                orbit_engine::InputId::default(),
            )
            .await?;
        }
        invalidation::viewers(
            &mut tx,
            b.universe,
            b.epoch,
            previous.as_ref().map(|state| state.leader),
            (!disbanded).then_some(state.leader),
            changed_viewers,
        )
        .await?;
        let chat_viewers: Vec<_> = chat_viewers.into_iter().collect();
        crate::chat::notify(&mut tx, b.universe, b.epoch, &chat_viewers).await?;
        crate::command_window::check(&mut tx, q.command_id).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(result)
    }
}
