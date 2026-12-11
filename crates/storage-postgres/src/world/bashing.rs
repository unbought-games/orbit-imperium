use super::*;

type Contacts = BTreeMap<PlayerId, RecentAttackContacts>;
type Bans = BTreeMap<PlayerId, BashingBanHistory>;

pub(super) async fn contacts(
    tx: &mut Tx<'_>,
    u: UniverseId,
    epoch: Epoch,
    target: BodyId,
    players: &[PlayerId],
    at: Timestamp,
) -> Result<Contacts, StoreError> {
    let ids: Vec<_> = players.iter().map(ToString::to_string).collect();
    let rows = sqlx::query_as::<_, (uuid::Uuid, i64, uuid::Uuid)>(
        "SELECT DISTINCT (item->>'attacker')::uuid, (item->>'at_ms')::bigint, e.input
         FROM world_evidence e CROSS JOIN LATERAL jsonb_array_elements(e.audits) item
         WHERE e.universe=$1 AND first_qualifying_attack(e.audits) IS NOT NULL
           AND (first_qualifying_attack(e.audits)->>'target_body')::uuid=$2
           AND (first_qualifying_attack(e.audits)->>'at_ms')::bigint > $3
           AND (first_qualifying_attack(e.audits)->>'at_ms')::bigint <= $4
           AND item->>'kind'='AttackEvidence' AND item->>'exempt_war' IS NULL AND item->>'epoch'=$5
           AND item->>'attacker'=ANY($6) ORDER BY 2,3,1",
    )
    .bind(u.0)
    .bind(target.0)
    .bind(at - DAY_MS)
    .bind(at)
    .bind(epoch.to_string())
    .bind(ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    let mut history = Contacts::new();
    for (player, time, _) in rows {
        history
            .entry(PlayerId(player))
            .or_default()
            .record(target, time);
    }
    Ok(history)
}

pub(super) async fn for_event(
    tx: &mut Tx<'_>,
    u: UniverseId,
    epoch: Epoch,
    input: &Input,
    fleets: &[MissionFleet],
    groups: &[AttackGroup],
) -> Result<(Contacts, Bans, WarRelations), StoreError> {
    let (fleet, at, first_launch, players) = match input {
        Input::Event(ScheduledEvent::FleetLegDue {
            fleet,
            expected_leg: MissionLeg::Outbound,
            ..
        }) => {
            let Some(fleet) = fleets.iter().find(|f| {
                f.id == *fleet && matches!(f.intent.mission, Mission::Attack | Mission::DestroyMoon)
            }) else {
                return Ok(Default::default());
            };
            (fleet, fleet.due_at, fleet.launched_at, vec![fleet.owner])
        }
        Input::Event(ScheduledEvent::AttackGroupDue { group, .. }) => {
            let Some(group) = groups
                .iter()
                .find(|g| g.id == *group && g.resolved_at.is_none())
            else {
                return Ok(Default::default());
            };
            let mut active = fleets
                .iter()
                .filter(|f| f.leg == MissionLeg::Outbound && group.members.contains(&f.id));
            let Some(fleet) = active.next() else {
                return Ok(Default::default());
            };
            let first_launch = active
                .clone()
                .map(|f| f.launched_at)
                .fold(fleet.launched_at, Timestamp::min);
            let players = std::iter::once(fleet.owner)
                .chain(active.map(|f| f.owner))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            (fleet, group.arrival_at, first_launch, players)
        }
        _ => return Ok(Default::default()),
    };
    let MissionDestination::Body {
        id, expected_owner, ..
    } = fleet.intent.destination
    else {
        return Ok(Default::default());
    };
    // Membership and diplomacy writes use the exclusive form of this gate. Hold
    // its shared side through revalidation and commit so one battle cannot observe
    // a partially applied departure or peace agreement. Independent battles can run together.
    sqlx::query("SELECT pg_advisory_xact_lock_shared(hashtextextended($1, 19))")
        .bind(format!("alliances:{u}:{epoch}"))
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    let mut parties = players.clone();
    parties.push(expected_owner);
    let relations = war_relations(tx, u, epoch, &parties, first_launch, at).await?;
    let history = contacts(tx, u, epoch, id, &players, at).await?;
    let players: Vec<_> = players
        .iter()
        .filter(|p| {
            history
                .get(p)
                .is_some_and(|h| h.count(id, at) >= BASHING_LIMIT)
        })
        .map(ToString::to_string)
        .collect();
    if players.is_empty() {
        return Ok((history, Bans::new(), relations));
    }
    let bans = bans(tx, u, players).await?;
    Ok((history, bans, relations))
}

async fn bans(tx: &mut Tx<'_>, u: UniverseId, players: Vec<String>) -> Result<Bans, StoreError> {
    let rows = sqlx::query_as::<_, (uuid::Uuid, i64, i64)>(
        "SELECT (edit->'moderation'->>'player')::uuid, count(*), max(r.applied_at)
         FROM world_edit_receipts r CROSS JOIN LATERAL jsonb_array_elements(r.result->'edits') edit
         WHERE r.universe=$1 AND lower(edit->>'op')='ban'
           AND edit->'moderation'->>'category'='bashing'
           AND edit->'moderation'->>'player'=ANY($2)
         GROUP BY 1",
    )
    .bind(u.0)
    .bind(players)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(rows
        .into_iter()
        .map(|(id, count, last_applied_at)| {
            (
                PlayerId(id),
                BashingBanHistory {
                    count: count as u64,
                    last_applied_at,
                },
            )
        })
        .collect())
}

pub(super) async fn save_decisions(
    tx: &mut Tx<'_>,
    input: &OrderedInput,
    audits: &[serde_json::Value],
) -> Result<(), StoreError> {
    let edits: Vec<_> = audits
        .iter()
        .filter(|entry| entry["kind"] == "BashingBan")
        .map(|moderation| serde_json::json!({"op":"ban", "moderation": moderation}))
        .collect();
    if !edits.is_empty() {
        let operation = derived_id(input.id, "bashing-bans");
        let receipt =
            serde_json::json!({"universe":input.universe,"operation_id":operation,"edits":edits});
        sqlx::query("INSERT INTO world_edit_receipts(universe,operation_id,request_hash,result,applied_at) VALUES($1,$2,$3,$4,$5)")
            .bind(input.universe.0).bind(operation).bind(hash(&receipt).0).bind(receipt).bind(input.at)
            .execute(&mut **tx).await.map_err(db_error)?;
    }
    Ok(())
}
