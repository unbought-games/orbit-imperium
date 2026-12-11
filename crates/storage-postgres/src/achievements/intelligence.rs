use super::earning::{Grant, observe};
use crate::{PgStore, StoreError, db_error, ordering::Tx};
use orbit_application::Binding;
use orbit_engine::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use uuid::Uuid;

mod acs;
mod landings;

fn body_target(fleet: &MissionFleet) -> Option<BodyId> {
    match fleet.intent.destination {
        MissionDestination::Body { id, .. } => Some(id),
        _ => None,
    }
}

async fn phalanx(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    report: &MissionReport,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    let (Actor::Player(scanner), Some(world)) = (i.actor, s.world.as_ref()) else {
        return Ok(());
    };
    let Some(scan) = &world.phalanx else {
        return Ok(());
    };
    grants.push(Grant::new(
        scanner,
        "is-this-thing-on",
        json!({"report":report.id}),
    ));
    let mut sightings = Vec::new();
    for (id, endpoints) in &scan.endpoints {
        let Some(fleet) = world.records.fleets.get(id) else {
            continue;
        };
        if fleet.owner == scanner {
            continue;
        }
        // The paid-scan projection is also the visibility authority for private links.
        let row =
            project_phalanx_fleet(scan.target, &world.records, fleet, endpoints, &scan.owners)
                .map_err(|_| StoreError::CorruptData)?;
        if let Some(PhalanxObservationV1::Fleet {
            phase, deadline, ..
        }) = row
        {
            sightings.push(json!({"fleet":id,"phase":phase,"deadline":deadline}));
        }
    }
    // The earliest scan at a given body and phase proves every later launch.
    // Keep the actual paid report identity and insert the batch in one round trip.
    if !sightings.is_empty() {
        sqlx::query("INSERT INTO achievement_observations(universe,epoch,input,kind,player,object,at_ms,phase,sequence,facts)
            SELECT $1,$2,$3,'intel-scan',$4,fleet,$5,$6,$7,jsonb_build_object('target',$8::uuid,'report',$9::uuid,'phase',s.phase,'deadline',deadline)
            FROM jsonb_to_recordset($10) s(fleet uuid,phase text,deadline jsonb)
            WHERE NOT EXISTS(SELECT FROM achievement_observations prior WHERE prior.universe=$1 AND prior.epoch=$2
                AND prior.player=$4 AND prior.kind='intel-scan' AND prior.object=s.fleet AND prior.facts->>'target'=$8::uuid::text
                AND prior.facts->>'phase'=s.phase) ON CONFLICT DO NOTHING")
            .bind(i.universe.0).bind(i.epoch.0).bind(i.id.0).bind(scanner.0).bind(i.at).bind(i.phase).bind(i.sequence)
            .bind(scan.target.0).bind(report.id.0).bind(sqlx::types::Json(sightings)).execute(&mut **tx).await.map_err(db_error)?;
    }
    Ok(())
}

async fn spy(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    f: &MissionFleet,
    r: &MissionReport,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    let Some(body) = body_target(f).and_then(|id| s.bodies.get(&id)) else {
        return Ok(());
    };
    let Some(payload) = r.payloads.get(&f.owner) else {
        return Ok(());
    };
    if body.owner == f.owner || payload["kind"] != "Espionage" {
        return Ok(());
    }
    let ev = json!({"report":r.id,"body":body.id});
    sqlx::query("INSERT INTO achievement_spy_contacts AS c(universe,epoch,player,body,target_owner,body_kind,galaxy,system,
            first_at,last_at,last_phase,last_sequence,last_input,last_report)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$9,$10,$11,$12,$13)
        ON CONFLICT(universe,epoch,player,body) DO UPDATE SET last_at=excluded.last_at,last_phase=excluded.last_phase,
            last_sequence=excluded.last_sequence,last_input=excluded.last_input,last_report=excluded.last_report
        WHERE (c.last_at,c.last_phase,c.last_sequence)<(excluded.last_at,excluded.last_phase,excluded.last_sequence)")
        .bind(i.universe.0).bind(i.epoch.0).bind(f.owner.0).bind(body.id.0).bind(body.owner.0).bind(format!("{:?}",body.kind))
        .bind(i64::from(body.coordinates.galaxy)).bind(i64::from(body.coordinates.system)).bind(i.at).bind(i.phase)
        .bind(i.sequence).bind(i.id.0).bind(r.id.0).execute(&mut **tx).await.map_err(db_error)?;
    grants.push(Grant::new(f.owner, "through-the-keyhole", ev.clone()));
    if body.kind == BodyKind::Moon {
        grants.push(Grant::new(f.owner, "lunar-reconnaissance", ev.clone()));
    }
    let ids: Vec<String> = sqlx::query_scalar(include_str!("intelligence/recon.sql"))
        .bind(i.universe.0)
        .bind(i.epoch.0)
        .bind(f.owner.0)
        .bind(body.owner.0)
        .bind(body.id.0)
        .bind(i.at)
        .bind(i64::from(body.coordinates.galaxy))
        .bind(i64::from(body.coordinates.system))
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?;
    grants.extend(
        ids.into_iter()
            .map(|id| Grant::new(f.owner, id, ev.clone())),
    );
    acs::after_spy(tx, i, s, f, r, body, grants).await
}

// A distinct report detail view can follow a previous bulk mark-read. Record the
// access to this exact report even if its read bit was already set. Authorization
// and report kind have been checked by the report detail reader.
pub(crate) async fn report_viewed(
    store: &PgStore,
    b: Binding,
    report: ReportId,
) -> Result<(), StoreError> {
    // Only rare candidate reports have an intel-ninja observation. Take the
    // database clock after that report has been delivered to the read path.
    let Ok(pool) = store.admission_pool() else {
        return Ok(());
    };
    let mut tx = store.begin_tx(pool).await?;
    let at = crate::ordering::now(&mut tx).await?;
    // Share the admission sequence for a detail view that races a recall in
    // the same millisecond. A due battle has phase zero and always goes first.
    let sequence = crate::ordering::next_sequence(&mut tx, b.universe).await?;
    sqlx::query("INSERT INTO achievement_observations(universe,epoch,input,kind,player,object,at_ms,phase,sequence,facts)
        SELECT n.universe,n.epoch,n.input,'intel-read',n.player,n.object,
               $5::bigint,1,$6::bigint,jsonb_build_object('source','detail')
        FROM achievement_observations n JOIN achievement_seasons s USING(universe,epoch)
        WHERE n.universe=$1 AND n.epoch=$2 AND n.player=$3 AND n.object=$4 AND n.kind='intel-ninja' AND s.earn_enabled
        ON CONFLICT DO NOTHING")
        .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(report.0).bind(at).bind(sequence).execute(&mut *tx).await.map_err(db_error)?;
    tx.commit().await.map_err(db_error)?;
    Ok(())
}

async fn attack_launch(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    f: &MissionFleet,
) -> Result<(), StoreError> {
    if f.intent.mission == Mission::Attack
        && let Some(target) = body_target(f)
    {
        observe(
            tx,
            i,
            "intel-attack",
            f.owner,
            f.id.0,
            json!({"target":target}),
        )
        .await?;
    }
    if f.intent.mission == Mission::Espionage
        && let Some(body) = body_target(f)
    {
        // Almost all probes fly independently of a delaying join.
        sqlx::query("INSERT INTO achievement_observations(universe,epoch,input,kind,player,object,at_ms,phase,sequence,facts)
            SELECT $1,$2,$3,'intel-probe',$4,$5,$6,$7,$8,'{}'::jsonb WHERE EXISTS (
                SELECT FROM achievement_observations d JOIN attack_groups g ON g.universe=d.universe AND g.id=(d.facts->>'group')::uuid
                WHERE g.universe=$1 AND d.epoch=$2 AND d.player=$4 AND d.kind='intel-delay'
                  AND d.facts->>'target'=$9::uuid::text AND g.data->>'resolved_at' IS NULL
                  AND (d.facts->>'new')::bigint>$6 AND (g.data->>'arrival_at')::bigint>$6) ON CONFLICT DO NOTHING")
            .bind(i.universe.0).bind(i.epoch.0).bind(i.id.0).bind(f.owner.0).bind(f.id.0).bind(i.at)
            .bind(i.phase).bind(i.sequence).bind(body.0).execute(&mut **tx).await.map_err(db_error)?;
    }
    Ok(())
}

async fn deployment_recall(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    old: &MissionFleet,
) -> Result<(), StoreError> {
    let Some(target) = body_target(old) else {
        return Ok(());
    };
    let proof:Option<Value>=sqlx::query_scalar("SELECT jsonb_build_object('scan',scan.facts->'report','attack',a.object,'deployment',scan.object)
        FROM achievement_observations scan JOIN achievement_observations a USING(universe,epoch,player)
        JOIN mission_fleets f ON f.universe=a.universe AND f.id=a.object
        LEFT JOIN attack_groups g ON g.universe=f.universe AND g.data->>'resolved_at' IS NULL AND (g.data->'members') ? f.id::text
        WHERE scan.universe=$1 AND scan.epoch=$2 AND scan.object=$3 AND scan.kind='intel-scan'
        AND scan.facts->>'phase'='Outbound' AND scan.facts->>'target'=$4::uuid::text
        AND a.kind='intel-attack' AND a.facts->>'target'=$4::uuid::text AND f.data->>'leg'='Outbound'
        AND (scan.at_ms,scan.phase,scan.sequence)<(a.at_ms,a.phase,a.sequence)
        AND (a.at_ms,a.phase,a.sequence)<($5,$6,$7)
        AND coalesce((g.data->>'arrival_at')::bigint,(f.data->>'due_at')::bigint) BETWEEN $8 AND $8::bigint+60000
        ORDER BY a.at_ms,a.phase,a.sequence LIMIT 1").bind(i.universe.0).bind(i.epoch.0).bind(old.id.0).bind(target.0)
        .bind(i.at).bind(i.phase).bind(i.sequence).bind(old.due_at).fetch_optional(&mut **tx).await.map_err(db_error)?;
    if let Some(proof) = proof {
        observe(tx, i, "intel-escape", old.owner, old.id.0, proof).await?;
    }
    Ok(())
}

pub(super) async fn capture(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    c: &ChangeSet,
    _rules: &Ruleset,
    grants: &mut Vec<Grant>,
) -> Result<(), StoreError> {
    let (Some(before), Some(after)) = (&s.world, &c.world) else {
        return landings::withdrawals(tx, i, s, c).await;
    };
    let old = &before.records;
    let new = &after.records;
    for f in new.fleets.values() {
        match old.fleets.get(&f.id) {
            None if f.leg == MissionLeg::Outbound => {
                attack_launch(tx, i, f).await?;
                acs::join(tx, i, f, old, new).await?;
            }
            Some(prev) if prev.leg != f.leg => {
                if prev.leg == MissionLeg::Outbound
                    && f.intent.mission == Mission::Espionage
                    && !new
                        .reports
                        .values()
                        .any(|r| r.event == i.id && r.fleet == Some(f.id) && r.kind == "Espionage")
                {
                    sqlx::query("DELETE FROM achievement_observations WHERE universe=$1 AND epoch=$2 AND kind='intel-probe' AND player=$3 AND object=$4")
                        .bind(i.universe.0).bind(i.epoch.0).bind(f.owner.0).bind(f.id.0).execute(&mut **tx).await.map_err(db_error)?;
                }
                if f.leg == MissionLeg::Returning
                    && f.return_reason == Some(MissionReturnReason::VoluntaryRecall)
                    && prev.leg == MissionLeg::Outbound
                {
                    match f.intent.mission {
                        Mission::Deploy => deployment_recall(tx, i, prev).await?,
                        Mission::Attack => acs::recall(tx, i, f, grants).await?,
                        _ => {}
                    }
                }
                landings::arrival(tx, i, prev, f).await?;
                if f.leg == MissionLeg::Returned
                    && f.intent.mission == Mission::Deploy
                    && f.return_reason == Some(MissionReturnReason::VoluntaryRecall)
                {
                    let evidence:Option<Value>=sqlx::query_scalar("SELECT facts FROM achievement_observations WHERE universe=$1 AND epoch=$2 AND kind='intel-escape' AND player=$3 AND object=$4 LIMIT 1")
                        .bind(i.universe.0).bind(i.epoch.0).bind(f.owner.0).bind(f.id.0).fetch_optional(&mut **tx).await.map_err(db_error)?;
                    if let Some(ev) = evidence {
                        grants.push(Grant::new(f.owner, "glad-i-checked", ev));
                    }
                }
            }
            _ => {}
        }
    }
    for r in new
        .reports
        .values()
        .filter(|r| r.event == i.id && !old.reports.contains_key(&r.id))
    {
        if r.kind == "Phalanx" {
            phalanx(tx, i, s, r, grants).await?;
        }
        let Some(f) = r.fleet.and_then(|id| old.fleets.get(&id)) else {
            continue;
        };
        match r.kind.as_str() {
            "Espionage" => spy(tx, i, s, f, r, grants).await?,
            "Combat" => landings::combat(tx, i, s, f, r, grants).await?,
            _ => {}
        }
    }
    // Removal evidence belongs after this input's combat evaluation.
    landings::withdrawals(tx, i, s, c).await?;
    if let (
        Actor::Player(player),
        Input::Command(Command::World {
            action: WorldAction::MarkReportRead { report },
        }),
    ) = (i.actor, &i.payload)
    {
        acs::acknowledge(tx, i, player, *report).await?;
    }
    Ok(())
}
