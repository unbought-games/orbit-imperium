use crate::ordering::*;
use crate::worker_observation::{self, Phase, Timer};
use crate::*;
use orbit_application::*;
use orbit_engine::*;
use sqlx::Row;
use std::collections::BTreeSet;
#[derive(Clone, Copy)]
pub(crate) enum CommitClaim<'a> {
    Serial(&'a Claim),
    Scoped(&'a ScopedClaim),
}
impl CommitClaim<'_> {
    fn input(&self) -> &OrderedInput {
        match self {
            Self::Serial(c) => &c.input,
            Self::Scoped(c) => &c.input,
        }
    }
}
impl PgStore {
    pub(crate) async fn commit(
        &self,
        claim: &Claim,
        outcome: TransitionResult,
    ) -> Result<CommitOutcome, StoreError> {
        self.commit_transition(CommitClaim::Serial(claim), outcome)
            .await
    }
    pub(crate) async fn commit_transition(
        &self,
        claim: CommitClaim<'_>,
        outcome: TransitionResult,
    ) -> Result<CommitOutcome, StoreError> {
        let revalidation = Timer::start(Phase::Revalidation);
        let i = claim.input();
        let mut tx = self.begin_tx(self.worker_pool()?).await?;
        if matches!(claim, CommitClaim::Serial(_)) {
            // A serial commit owns the universe ordering gate but never changes
            // its key. A report publisher holding a recipient row must be able
            // to create its first update head (FK KEY SHARE) before we take
            // that recipient lock below.
            sqlx::query("SELECT id FROM universes WHERE id=$1 FOR NO KEY UPDATE")
                .bind(i.universe.0)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db_error)?
                .ok_or(StoreError::NotFound)?;
        }
        // Immutable admitted inputs are the retry authority. Lock the input row
        // so concurrent duplicate commits observe the first terminal receipt.
        // This remains in the same transaction as state, completion and delivery.
        let command =
            sqlx::query("SELECT input,done,receipt FROM commands WHERE input_id=$1 FOR UPDATE")
                .bind(i.id.0)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db_error)?;
        let record = match command {
            Some(row) => {
                let recorded: OrderedInput = decode(row.try_get("input").map_err(db_error)?)?;
                if recorded != *i {
                    return Err(StoreError::Conflict);
                }
                if row.try_get::<bool, _>("done").map_err(db_error)? {
                    let receipt: Receipt = decode(row.try_get("receipt").map_err(db_error)?)?;
                    if matches!(receipt.status, ReceiptStatus::Pending) {
                        return Err(StoreError::CorruptData);
                    }
                    return Ok(CommitOutcome::Committed {
                        input_id: i.id,
                        receipt: Some(receipt),
                    });
                }
                true
            }
            None => {
                if let Some(row) = sqlx::query(
                    "SELECT input,done,cancelled FROM scheduled_events WHERE id=$1 FOR UPDATE",
                )
                .bind(i.id.0)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db_error)?
                {
                    let recorded: OrderedInput = decode(row.try_get("input").map_err(db_error)?)?;
                    if recorded != *i {
                        return Err(StoreError::Conflict);
                    }
                    if row.try_get::<bool, _>("cancelled").map_err(db_error)? {
                        self.observe_event(RuntimeEvent::StaleCommit);
                        return Ok(CommitOutcome::StaleClaim);
                    }
                    if row.try_get::<bool, _>("done").map_err(db_error)? {
                        return Ok(CommitOutcome::Committed {
                            input_id: i.id,
                            receipt: None,
                        });
                    }
                    true
                } else {
                    false
                }
            }
        };
        if !record {
            self.observe_event(RuntimeEvent::StaleCommit);
            return Ok(CommitOutcome::StaleClaim);
        }
        let valid = match claim {
            CommitClaim::Serial(c) => valid_claim(&mut tx, c).await?,
            CommitClaim::Scoped(c) => crate::scoped_ordering::valid(&mut tx, c).await?,
        };
        if !valid {
            self.observe_event(RuntimeEvent::StaleCommit);
            return Ok(CommitOutcome::StaleClaim);
        }
        let alliance_hold = if crate::holding::requires_lock(&i.payload) {
            let wait = Timer::start(Phase::AllianceWait);
            crate::holding::lock(&mut tx, i.universe, i.epoch).await?;
            let hold = Timer::start(Phase::AllianceHold);
            drop(wait);
            Some(hold)
        } else {
            None
        };
        if matches!(claim, CommitClaim::Scoped(_))
            && let (Actor::Player(owner), Input::Command(Command::World { action })) =
                (i.actor, &i.payload)
        {
            crate::scope_references::lock_fleet_dependencies(&mut tx, owner, action, true).await?;
        }
        // Serialize report preferences and publication for a recipient during revalidation.
        if let Actor::Player(recipient) = i.actor
            && let Input::Command(Command::World { action }) = &i.payload
        {
            let reports: Vec<_> = action.report_ids().iter().map(|id| id.0).collect();
            if !reports.is_empty() {
                sqlx::query("SELECT recipient FROM mission_report_recipients WHERE report=ANY($1) AND recipient=$2 ORDER BY report FOR UPDATE")
                    .bind(&reports).bind(recipient.0).fetch_all(&mut *tx).await.map_err(db_error)?;
            }
        }
        let rt = runtime(&mut tx, i.universe).await?;
        let (mut facts, rules) = match claim {
            CommitClaim::Serial(_) => {
                let at = now(&mut tx).await?;
                let frontier: i64 = rt.try_get("frontier").map_err(db_error)?;
                if head(&mut tx, i.universe, at.max(frontier)).await?.as_ref() != Some(i) {
                    return Err(StoreError::CorruptData);
                }
                let rules = crate::facts::rules(&mut tx, i.universe).await?;
                let facts = crate::facts::load(
                    &mut tx,
                    i.universe,
                    i.epoch,
                    &rules,
                    i.actor,
                    &i.payload,
                    Some(i.id),
                )
                .await?;
                (facts, rules)
            }
            CommitClaim::Scoped(c) => {
                let snapshot = crate::scoped_facts::load_execution(&mut tx, i, &c.scopes).await?;
                (snapshot.state, snapshot.rules)
            }
        };
        let gesture = crate::paired_activity::project(&mut facts, i, &rules)?;
        let lease_until = match claim {
            CommitClaim::Serial(c) => c.lease_until,
            CommitClaim::Scoped(c) => c.lease_until,
        };
        crate::facts::manufacturing_window(&mut tx, &mut facts, i, lease_until).await?;
        crate::facts::validate_rule_references(&mut tx, &facts).await?;
        if let TransitionResult::Applied(change) = &outcome
            && (change.input != i.id
                || change.profile_hash != facts.profile_hash
                || change.expected_facts_hash != hash(&facts)
                || change.expected_collection_revisions != facts.collection_revisions)
        {
            return Ok(CommitOutcome::Conflict);
        }
        drop(revalidation);
        let persistence = Timer::start(Phase::Persistence);
        #[cfg(feature = "test-support")]
        let paired = gesture.is_some();
        let recorded_gesture = if let Some(gesture) = gesture {
            Box::pin(gesture.save(&mut tx, i, rt.try_get("mode_generation").map_err(db_error)?))
                .await?
        } else {
            false
        };
        let mut result_ids = Vec::new();
        match &outcome {
            TransitionResult::InvalidState(_) => return Err(StoreError::CorruptData),
            TransitionResult::Rejected(_) => {}
            TransitionResult::Applied(change) => {
                match persist_changes(
                    &mut tx,
                    i,
                    &facts,
                    &rules,
                    change,
                    match claim {
                        CommitClaim::Scoped(c) => Some(&c.scopes),
                        _ => None,
                    },
                )
                .await
                {
                    Ok(ids) => {
                        if self.newspaper_enabled {
                            crate::press_evidence::capture_game_changes(&mut tx, i, &facts, change)
                                .await?;
                        }
                        result_ids = ids;
                    }
                    Err(StoreError::Conflict) => return Ok(CommitOutcome::Conflict),
                    Err(error) => return Err(error),
                }
            }
        }
        let receipt = match i.actor {
            Actor::Player(player) => {
                let mut receipt:Receipt=decode(sqlx::query_scalar("SELECT receipt FROM commands WHERE input_id=$1 AND universe=$2 AND actor=$3").bind(i.id.0).bind(i.universe.0).bind(player.0).fetch_one(&mut *tx).await.map_err(db_error)?)?;
                let revision: i64 = sqlx::query_scalar(
                    "SELECT revision FROM viewer_heads WHERE universe=$1 AND player=$2",
                )
                .bind(i.universe.0)
                .bind(player.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_error)?;
                receipt.executed_at = Some(i.at);
                receipt.status = match &outcome {
                    TransitionResult::Applied(_) => ReceiptStatus::Committed {
                        result_ids,
                        minimum_viewer_revision: revision.to_string(),
                    },
                    TransitionResult::Rejected(code) => {
                        ReceiptStatus::Rejected { code: code.clone() }
                    }
                    TransitionResult::InvalidState(_) => return Err(StoreError::CorruptData),
                };
                sqlx::query("UPDATE commands SET receipt=$2,done=true WHERE input_id=$1")
                    .bind(i.id.0)
                    .bind(sqlx::types::Json(&receipt))
                    .execute(&mut *tx)
                    .await
                    .map_err(db_error)?;
                Some(receipt)
            }
            Actor::Scheduler => {
                sqlx::query("UPDATE scheduled_events SET done=true WHERE id=$1")
                    .bind(i.id.0)
                    .execute(&mut *tx)
                    .await
                    .map_err(db_error)?;
                None
            }
        };
        if receipt.is_some() {
            sqlx::query("SELECT capture_committed_activity($1)")
                .bind(i.id.0)
                .execute(&mut *tx)
                .await
                .map_err(db_error)?;
        }
        let mut viewers = match &outcome {
            TransitionResult::Applied(change) => change.affected_viewers.clone(),
            _ => BTreeSet::new(),
        };
        if recorded_gesture && let Actor::Player(player) = i.actor {
            viewers.insert(player);
        }
        crate::updates::append_updates(&mut tx, i, receipt.as_ref(), &viewers).await?;
        // Evaluate against the persisted result before taking the final scoped
        // ordering fence. A stale commit rolls its grants and evidence back too.
        if let TransitionResult::Applied(change) = &outcome {
            Box::pin(crate::achievements::earning::capture(
                &mut tx, i, &facts, change, &rules,
            ))
            .await?;
        }
        let cursor = match claim {
            CommitClaim::Serial(c) => c
                .prior_cursor
                .checked_add(1)
                .ok_or(StoreError::CorruptData)?,
            CommitClaim::Scoped(_) => next_sequence(&mut tx, i.universe).await?,
        };
        #[cfg(feature = "test-support")]
        {
            self.test_fault("after_writes").await?;
            self.test_input_fault("after_writes", i).await?;
        }
        let mut _final_hold = None;
        match claim {
            CommitClaim::Serial(_) => {
                sqlx::query("UPDATE universe_runtime SET cursor=$2,claim_input=NULL,claim_owner=NULL,claim_token=NULL,lease_until=NULL WHERE universe=$1").bind(i.universe.0).bind(cursor).execute(&mut *tx).await.map_err(db_error)?;
            }
            CommitClaim::Scoped(c) => {
                let fence = Timer::start(Phase::ScopedFence);
                let waiting = std::time::Instant::now();
                crate::scoped_ordering::control(&mut tx, i.universe).await?;
                crate::scoped_ordering::lock_scopes(&mut tx, i.universe, &c.scopes, false).await?;
                self.observer
                    .duration(RuntimeStage::OrderingWait, waiting.elapsed());
                _final_hold = Some(self.timer(RuntimeStage::OrderingHold));
                if !crate::scoped_ordering::valid(&mut tx, c).await? {
                    self.observe_event(RuntimeEvent::StaleCommit);
                    return Ok(CommitOutcome::StaleClaim);
                }
                drop(fence);
                sqlx::query("UPDATE execution_scopes SET claim_input=NULL,claim_owner=NULL,claim_token=NULL,lease_until=NULL,resolved_at=$3,resolved_phase=$4,resolved_ordinal=$5 WHERE universe=$1 AND key=ANY($2)")
                    .bind(i.universe.0).bind(crate::admission::scope_keys(&c.scopes)).bind(i.at).bind(i.phase).bind(i.sequence).execute(&mut *tx).await.map_err(db_error)?;
            }
        }
        sqlx::query("DELETE FROM input_scopes WHERE universe=$1 AND input_id=$2")
            .bind(i.universe.0)
            .bind(i.id.0)
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        #[cfg(feature = "test-support")]
        {
            self.test_fault("before_commit").await?;
            if paired {
                self.test_fault("before_commit:Presence").await?;
            }
            self.test_input_fault("before_commit", i).await?;
        }
        if matches!(&outcome, TransitionResult::Applied(_)) {
            crate::community_rewards::capture_command(&mut tx, i).await?;
        }
        let committed_at = now(&mut tx).await?;
        drop(persistence);
        let commit = Timer::start(Phase::Commit);
        tx.commit().await.map_err(db_error)?;
        worker_observation::acknowledged(&outcome);
        drop(alliance_hold);
        drop(commit);
        drop(_final_hold);
        self.observe_event(RuntimeEvent::Committed);
        self.observer.duration(
            RuntimeStage::Settlement,
            std::time::Duration::from_millis(committed_at.saturating_sub(i.at).max(0) as u64),
        );
        #[cfg(feature = "test-support")]
        {
            self.test_fault("after_commit").await?;
            if paired {
                self.test_fault("after_commit:Presence").await?;
            }
            self.test_input_fault("after_commit", i).await?;
        }
        Ok(CommitOutcome::Committed {
            input_id: i.id,
            receipt,
        })
    }
}

/// Shared persistence for engine changes, including explicit world edits.
pub(crate) async fn persist_changes(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    facts: &GameState,
    rules: &Ruleset,
    change: &ChangeSet,
    claimed_scopes: Option<&BTreeSet<ScopeKey>>,
) -> Result<Vec<String>, StoreError> {
    let rt = runtime(tx, i.universe).await?;
    let mut result_ids = Vec::new();
    crate::objectives::validate_changes(i, facts, change, claimed_scopes)?;
    for body in &change.bodies {
        let Some(previous) = facts.bodies.get(&body.id) else {
            match body.kind {
                BodyKind::Planet => {
                    crate::colonization::insert_colony(tx, i, facts, change, body).await?
                }
                BodyKind::Moon => crate::moons::insert_moon(tx, i, facts, change, body).await?,
            }
            result_ids.push(body.id.to_string());
            continue;
        };
        let updated=sqlx::query("UPDATE bodies SET amounts=$2,carry=$3,checkpoint_at=$4,revision=$5,name=$8 WHERE id=$1 AND revision=$6 AND universe=$7").bind(body.id.0).bind(sqlx::types::Json(body.checkpoint.amounts)).bind(sqlx::types::Json(body.checkpoint.carry)).bind(body.checkpoint.at).bind(body.revision).bind(previous.revision).bind(i.universe.0).bind(&body.name).execute(&mut **tx).await.map_err(db_error)?;
        if updated.rows_affected() != 1 {
            return Err(StoreError::Conflict);
        }
        for (building, level) in body
            .levels
            .iter()
            .filter(|(key, level)| previous.levels.get(key) != Some(*level))
        {
            sqlx::query("UPDATE building_levels SET level=$3 WHERE body=$1 AND building=$2")
                .bind(body.id.0)
                .bind(format!("{building:?}"))
                .bind(i64::from(*level))
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
        }
    }
    let mut collections = BTreeSet::new();
    for operation in &change.constructions {
        crate::entities::save_construction(
            tx,
            i.universe,
            operation,
            facts.constructions.get(&operation.id),
        )
        .await?;
        if let Some(material) = &operation.progression {
            sqlx::query("UPDATE constructions SET progression=$2 WHERE id=$1")
                .bind(operation.id.0)
                .bind(sqlx::types::Json(material))
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
        }
        collections.insert(operation.body);
        result_ids.push(operation.id.to_string());
    }
    for body in collections {
        sqlx::query("INSERT INTO collection_heads(universe,kind,key,revision) VALUES($1,'constructions',$2,1) ON CONFLICT(universe,kind,key) DO UPDATE SET revision=collection_heads.revision+1").bind(i.universe.0).bind(body.0).execute(&mut **tx).await.map_err(db_error)?;
    }
    let mut changed_collections = BTreeSet::new();
    for fleet in &change.fleets {
        crate::entities::save_fleet(tx, i.universe, fleet, facts.fleets.get(&fleet.id)).await?;
        changed_collections.insert(("fleets".to_owned(), fleet.owner.0));
        result_ids.push(fleet.id.to_string());
    }
    for ships in &change.inventories {
        let previous = facts
            .inventories
            .iter()
            .find(|v| v.body == ships.body && v.owner == ships.owner && v.item == ships.item);
        if let Some(previous) = previous {
            // Read aliases share one logical inventory identity. Keep the saved key,
            // and retain the revision and exactly-one-row checks (including collisions).
            let legacy = (ships.item == ManufacturedItem::Ship(ShipType::Dreadnought))
                .then(|| serde_json::json!({"kind":"Ship","id":"Deathstar"}));
            let n = sqlx::query("UPDATE inventories SET count=$4,revision=$5 WHERE body=$1 AND owner=$2 AND (item=$3 OR item=$7) AND revision=$6")
                .bind(ships.body.0).bind(ships.owner.0).bind(sqlx::types::Json(ships.item))
                .bind(ships.count).bind(ships.revision).bind(previous.revision).bind(legacy)
                .execute(&mut **tx).await.map_err(db_error)?;
            worker_observation::wrote_stacks(n.rows_affected());
            if n.rows_affected() != 1 {
                return Err(StoreError::Conflict);
            }
        } else {
            let inserted = sqlx::query(
                "INSERT INTO inventories(body,owner,item,count,revision) VALUES($1,$2,$3,$4,$5)",
            )
            .bind(ships.body.0)
            .bind(ships.owner.0)
            .bind(sqlx::types::Json(ships.item))
            .bind(ships.count)
            .bind(ships.revision)
            .execute(&mut **tx)
            .await
            .map_err(db_error)?;
            worker_observation::wrote_stacks(inserted.rows_affected());
        }
        changed_collections.insert((format!("inventory:{}", ships.owner), ships.body.0));
    }
    for research in &change.research {
        validate_research_catalog(research, rules).map_err(|_| StoreError::CorruptData)?;
        let previous = facts
            .research
            .get(&research.owner)
            .ok_or(StoreError::CorruptData)?;
        for (key, level) in &research.levels {
            let n=sqlx::query("UPDATE research_levels SET level=$3,revision=$4 WHERE owner=$1 AND research=$2 AND revision=$5").bind(research.owner.0).bind(format!("{key:?}")).bind(i64::from(*level)).bind(research.revision).bind(previous.revision).execute(&mut **tx).await.map_err(db_error)?;
            if n.rows_affected() != 1 {
                return Err(StoreError::Conflict);
            }
        }
        changed_collections.insert(("research".to_owned(), research.owner.0));
    }
    for (kind, key) in changed_collections {
        sqlx::query("INSERT INTO collection_heads(universe,kind,key,revision) VALUES($1,$2,$3,1) ON CONFLICT(universe,kind,key) DO UPDATE SET revision=collection_heads.revision+1").bind(i.universe.0).bind(kind).bind(key).execute(&mut **tx).await.map_err(db_error)?;
    }
    if i.protocol >= 3 {
        crate::progression_state::save(tx, i.universe, facts, change).await?;
        result_ids.extend(change.research_operations.iter().map(|x| x.id.to_string()));
        result_ids.extend(
            change
                .manufacturing_batches
                .iter()
                .map(|x| x.id.to_string()),
        );
    }
    if let Some(world) = &change.world {
        crate::mission_sites::save(tx, i, facts, &world.records, claimed_scopes, rules).await?;
        crate::world::save(tx, i, facts, world).await?;
        if crate::phalanx::target(&i.payload).is_some() {
            result_ids.extend(
                world
                    .records
                    .reports
                    .keys()
                    .filter(|id| {
                        !facts
                            .world
                            .as_ref()
                            .is_some_and(|w| w.records.reports.contains_key(id))
                    })
                    .map(ToString::to_string),
            );
        }
        let previous = &facts
            .world
            .as_ref()
            .ok_or(StoreError::CorruptData)?
            .records
            .fleets;
        for fleet in world.records.fleets.values() {
            let old = previous.get(&fleet.id);
            if fleet.intent.mission == Mission::Hold
                && old.is_none_or(|f| f.intent.destination != fleet.intent.destination)
            {
                crate::holding::extend_pending(tx, i, fleet).await?;
            }
            if old.is_none()
                && let MissionDestination::Body {
                    id,
                    expected_kind: BodyKind::Moon,
                    ..
                } = fleet.intent.destination
            {
                crate::moon_removal::extend_pending(tx, i, id, fleet).await?;
            }
        }
        result_ids.extend(
            world
                .records
                .attack_groups
                .keys()
                .filter(|id| {
                    !facts
                        .world
                        .as_ref()
                        .is_some_and(|w| w.records.attack_groups.contains_key(id))
                })
                .map(ToString::to_string),
        );
        result_ids.extend(
            world
                .records
                .missiles
                .keys()
                .filter(|id| {
                    !facts
                        .world
                        .as_ref()
                        .is_some_and(|w| w.records.missiles.contains_key(id))
                })
                .map(ToString::to_string),
        );
        result_ids.extend(
            world
                .records
                .fleets
                .keys()
                .filter(|id| {
                    !facts
                        .world
                        .as_ref()
                        .is_some_and(|w| w.records.fleets.contains_key(id))
                })
                .map(ToString::to_string),
        );
    }
    for report in &change.reports {
        crate::entities::save_report(tx, i.universe, report).await?;
    }
    for cancelled in &change.cancelled_events {
        let cancelled_ids: Vec<uuid::Uuid> = sqlx::query_scalar("UPDATE scheduled_events SET cancelled=true WHERE universe=$1 AND event=$2 AND NOT done AND NOT cancelled RETURNING id")
            .bind(i.universe.0).bind(sqlx::types::Json(cancelled)).fetch_all(&mut **tx).await.map_err(db_error)?;
        for id in cancelled_ids {
            if let Some(scopes_held) = claimed_scopes {
                let scopes =
                    crate::scoped_ordering::declarations(tx, i.universe, InputId(id)).await?;
                validate_successor_scopes(scopes_held, &scopes)
                    .map_err(|_| StoreError::CorruptData)?;
            }
            sqlx::query("DELETE FROM input_scopes WHERE universe=$1 AND input_id=$2")
                .bind(i.universe.0)
                .bind(id)
                .execute(&mut **tx)
                .await
                .map_err(db_error)?;
        }
    }
    for new_event in &change.events {
        if let ScheduledEvent::EmpireDeletionDue { player } = new_event.event {
            crate::empire_deletion::cancel_checks(tx, i.universe, player, i.id).await?;
        }
        if new_event.at <= i.at {
            return Err(StoreError::CorruptData);
        }
        let sequence = next_sequence(tx, i.universe).await?;
        let next = OrderedInput {
            schema_version: i.schema_version,
            id: new_event.id,
            universe: i.universe,
            epoch: i.epoch,
            actor: Actor::Scheduler,
            at: new_event.at,
            phase: 0,
            sequence,
            protocol: i.protocol,
            profile_hash: change.profile_hash.clone(),
            payload: Input::Event(new_event.event.clone()),
        };
        sqlx::query("INSERT INTO scheduled_events(id,universe,at_ms,sequence,input,event) VALUES($1,$2,$3,$4,$5,$6)").bind(new_event.id.0).bind(i.universe.0).bind(new_event.at).bind(sequence).bind(sqlx::types::Json(&next)).bind(sqlx::types::Json(&new_event.event)).execute(&mut **tx).await.map_err(db_error)?;
        if claimed_scopes.is_some()
            || rt.try_get::<String, _>("executor_mode").map_err(db_error)? != "serial"
        {
            let scopes =
                crate::scoped_facts::select(tx, i.universe, Actor::Scheduler, &next.payload)
                    .await?
                    .scopes();
            if let Some(scopes_held) = claimed_scopes {
                validate_successor_scopes(scopes_held, &scopes)
                    .map_err(|_| StoreError::CorruptData)?;
            }
            crate::admission::register(tx, &next, &scopes).await?;
        }
    }
    if rt.try_get::<String, _>("executor_mode").map_err(db_error)? != "serial" {
        crate::empire_deletion::refresh_checks(tx, i.universe, &change.affected_viewers, i.id)
            .await?;
    }
    for viewer in &change.affected_viewers {
        let updated=sqlx::query("UPDATE viewer_heads SET revision=revision+1,changed_at=$3,changed_at_generation=$4 WHERE universe=$1 AND player=$2").bind(i.universe.0).bind(viewer.0).bind(i.at).bind(rt.try_get::<i64,_>("mode_generation").map_err(db_error)?).execute(&mut **tx).await.map_err(db_error)?;
        if updated.rows_affected() != 1 {
            return Err(StoreError::CorruptData);
        }
    }
    Ok(result_ids)
}
