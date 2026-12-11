use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) async fn membership(
    tx: &mut Tx<'_>,
    b: Binding,
    player: PlayerId,
) -> Result<Option<Uuid>, StoreError> {
    sqlx::query_scalar(
        "SELECT alliance FROM alliance_memberships WHERE universe=$1 AND epoch=$2 AND player=$3",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(player.0)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)
}
pub(crate) async fn load(
    tx: &mut Tx<'_>,
    universe: UniverseId,
    epoch: Epoch,
    id: Uuid,
) -> Result<AllianceState, StoreError> {
    let row = sqlx::query("SELECT * FROM alliances WHERE universe=$1 AND epoch=$2 AND id=$3")
        .bind(universe.0)
        .bind(epoch.0)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::NotFound)?;
    let members = sqlx::query(
        "SELECT player,joined_at,roles FROM alliance_memberships WHERE alliance=$1 ORDER BY player",
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?
    .into_iter()
    .map(|r| {
        Ok(StateMember {
            player: PlayerId(r.try_get("player").map_err(db_error)?),
            joined_at: r.try_get("joined_at").map_err(db_error)?,
            roles: r
                .try_get::<sqlx::types::Json<Vec<Uuid>>, _>("roles")
                .map_err(db_error)?
                .0,
        })
    })
    .collect::<Result<Vec<_>, StoreError>>()?;
    let applications=sqlx::query("SELECT id,player,text,created_at FROM alliance_applications WHERE alliance=$1 ORDER BY created_at,id").bind(id).fetch_all(&mut **tx).await.map_err(db_error)?.into_iter().map(|r|Ok(StateApplication{id:r.try_get("id").map_err(db_error)?,player:PlayerId(r.try_get("player").map_err(db_error)?),text:r.try_get("text").map_err(db_error)?,created_at:r.try_get("created_at").map_err(db_error)?})).collect::<Result<Vec<_>,StoreError>>()?;
    Ok(AllianceState {
        presentation: crate::alliance_presentation::load(tx, id).await?,
        id,
        name: row.try_get("name").map_err(db_error)?,
        tag: row.try_get("tag").map_err(db_error)?,
        leader: PlayerId(row.try_get("leader").map_err(db_error)?),
        recruitment: recruitment(&row)?,
        public_text: row.try_get("public_text").map_err(db_error)?,
        recruitment_profile: row
            .try_get::<sqlx::types::Json<_>, _>("recruitment_profile")
            .map_err(db_error)?
            .0,
        invitation: row.try_get("invitation").map_err(db_error)?,
        revision: row.try_get::<i64, _>("revision").map_err(db_error)? as u64,
        roles: row
            .try_get::<sqlx::types::Json<_>, _>("roles")
            .map_err(db_error)?
            .0,
        posts: row
            .try_get::<sqlx::types::Json<_>, _>("posts")
            .map_err(db_error)?
            .0,
        audit: row
            .try_get::<sqlx::types::Json<_>, _>("audit")
            .map_err(db_error)?
            .0,
        members,
        applications,
    })
}
pub(super) fn recruitment(row: &PgRow) -> Result<AllianceRecruitment, StoreError> {
    match row.try_get::<&str, _>("recruitment").map_err(db_error)? {
        "Open" => Ok(AllianceRecruitment::Open),
        "Application" => Ok(AllianceRecruitment::Application),
        "Closed" => Ok(AllianceRecruitment::Closed),
        _ => Err(StoreError::CorruptData),
    }
}
pub(crate) async fn save(
    tx: &mut Tx<'_>,
    b: Binding,
    s: &AllianceState,
) -> Result<BTreeSet<PlayerId>, StoreError> {
    let recruitment = match s.recruitment {
        AllianceRecruitment::Open => "Open",
        AllianceRecruitment::Application => "Application",
        AllianceRecruitment::Closed => "Closed",
    };
    sqlx::query("INSERT INTO alliances(universe,epoch,id,name,tag,leader,recruitment,public_text,revision,roles,posts,audit) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12) ON CONFLICT(id) DO UPDATE SET name=EXCLUDED.name,tag=EXCLUDED.tag,leader=EXCLUDED.leader,recruitment=EXCLUDED.recruitment,public_text=EXCLUDED.public_text,revision=EXCLUDED.revision,roles=EXCLUDED.roles,posts=EXCLUDED.posts,audit=EXCLUDED.audit")
        .bind(b.universe.0).bind(b.epoch.0).bind(s.id).bind(&s.name).bind(&s.tag).bind(s.leader.0).bind(recruitment).bind(&s.public_text).bind(i64::try_from(s.revision).map_err(|_|StoreError::Conflict)?).bind(sqlx::types::Json(&s.roles)).bind(sqlx::types::Json(&s.posts)).bind(sqlx::types::Json(&s.audit)).execute(&mut **tx).await.map_err(db_error)?;
    sqlx::query("UPDATE alliances SET recruitment_profile=$2,invitation=$3 WHERE id=$1")
        .bind(s.id)
        .bind(sqlx::types::Json(&s.recruitment_profile))
        .bind(s.invitation)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    sqlx::query("DELETE FROM alliance_memberships WHERE alliance=$1")
        .bind(s.id)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    for m in &s.members {
        sqlx::query("INSERT INTO alliance_memberships(universe,epoch,player,alliance,joined_at,roles) VALUES($1,$2,$3,$4,$5,$6)").bind(b.universe.0).bind(b.epoch.0).bind(m.player.0).bind(s.id).bind(m.joined_at).bind(sqlx::types::Json(&m.roles)).execute(&mut **tx).await.map_err(db_error)?;
    }
    save_applications(tx, b, s).await
}

async fn save_applications(
    tx: &mut Tx<'_>,
    b: Binding,
    s: &AllianceState,
) -> Result<BTreeSet<PlayerId>, StoreError> {
    let rows: Vec<(Uuid, Vec<Uuid>)> = sqlx::query_as(
        "SELECT id, notified_reviewers FROM alliance_applications WHERE alliance=$1",
    )
    .bind(s.id)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    let mut previous: BTreeMap<_, _> = rows.into_iter().collect();
    let mut changed = BTreeSet::new();
    let reviewers: BTreeSet<_> = if s.applications.is_empty() {
        BTreeSet::new()
    } else {
        s.members
            .iter()
            .filter(|m| {
                s.permissions(m.player)
                    .contains(&AlliancePermission::ProcessApplications)
            })
            .map(|m| m.player.0)
            .collect()
    };
    for application in &s.applications {
        if let Some(mut delivered) = previous.remove(&application.id) {
            let before = delivered.len();
            delivered.retain(|id| {
                if reviewers.contains(id) {
                    return true;
                }
                changed.insert(PlayerId(*id));
                false
            });
            if delivered.len() != before {
                sqlx::query("UPDATE alliance_applications SET notified_reviewers=$2 WHERE id=$1")
                    .bind(application.id)
                    .bind(delivered)
                    .execute(&mut **tx)
                    .await
                    .map_err(db_error)?;
            }
        } else {
            let recipients: Vec<_> = reviewers.iter().copied().collect();
            sqlx::query(
                "INSERT INTO alliance_applications(id, universe, epoch, alliance, player, text, created_at, notified_reviewers)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8)"
            ).bind(application.id).bind(b.universe.0).bind(b.epoch.0).bind(s.id)
            .bind(application.player.0).bind(&application.text).bind(application.created_at).bind(&recipients)
            .execute(&mut **tx).await.map_err(db_error)?;
            changed.extend(recipients.into_iter().map(PlayerId));
        }
    }
    if !previous.is_empty() {
        let removed: Vec<_> = previous.keys().copied().collect();
        sqlx::query("DELETE FROM alliance_applications WHERE id=ANY($1)")
            .bind(removed)
            .execute(&mut **tx)
            .await
            .map_err(db_error)?;
        changed.extend(previous.into_values().flatten().map(PlayerId));
    }
    Ok(changed)
}

pub(crate) async fn withdraw_applications(
    tx: &mut Tx<'_>,
    b: Binding,
    player: PlayerId,
    already_revised: Option<Uuid>,
) -> Result<BTreeSet<PlayerId>, StoreError> {
    let withdrawn: Vec<Uuid> = sqlx::query_scalar(
        "WITH removed AS (
            DELETE FROM alliance_applications WHERE universe=$1 AND epoch=$2 AND player=$3 RETURNING alliance, notified_reviewers
         ), revised AS (
            UPDATE alliances SET revision=revision+1 WHERE id IN (SELECT alliance FROM removed) AND id IS DISTINCT FROM $4
         ) SELECT DISTINCT unnest(notified_reviewers) FROM removed"
    ).bind(b.universe.0).bind(b.epoch.0).bind(player.0).bind(already_revised)
     .fetch_all(&mut **tx).await.map_err(db_error)?;
    Ok(withdrawn.into_iter().map(PlayerId).collect())
}

pub(crate) async fn history(
    tx: &mut Tx<'_>,
    b: Binding,
    before: Option<&AllianceState>,
    after: Option<&AllianceState>,
    at: i64,
    source: Uuid,
    kicked: Option<PlayerId>,
) -> Result<BTreeSet<Uuid>, StoreError> {
    let mut chat_viewers = BTreeSet::new();
    if let Some(old) = before {
        for m in &old.members {
            if after
                .is_some_and(|s| s.is_member(m.player) && s.name == old.name && s.tag == old.tag)
            {
                continue;
            }
            if !after.is_some_and(|s| s.is_member(m.player)) {
                chat_viewers.insert(m.player.0);
                let kind = if after.is_none() {
                    "AllianceDisbanded"
                } else if kicked == Some(m.player) {
                    "AllianceKicked"
                } else {
                    "AllianceLeft"
                };
                crate::empire_history::append(
                    tx,
                    m.player,
                    format!("alliance:{source}:leave"),
                    kind,
                    at,
                    serde_json::json!({"alliance":old.id,"name":old.name,"tag":old.tag}),
                    None,
                )
                .await?;
            }
            let departure = match after {
                None => "disbanded",
                Some(state) if state.is_member(m.player) => "renamed",
                Some(_) if kicked == Some(m.player) => "kicked",
                Some(_) => "left",
            };
            sqlx::query("UPDATE alliance_affiliation_history SET valid_until=$4,departure_reason=$5 WHERE universe=$1 AND epoch=$2 AND player=$3 AND valid_until IS NULL").bind(b.universe.0).bind(b.epoch.0).bind(m.player.0).bind(at).bind(departure).execute(&mut **tx).await.map_err(db_error)?;
        }
    }
    if let Some(new) = after {
        for m in &new.members {
            if before
                .is_some_and(|s| s.is_member(m.player) && s.name == new.name && s.tag == new.tag)
            {
                continue;
            }
            chat_viewers.insert(m.player.0);
            if !before.is_some_and(|s| s.is_member(m.player)) {
                crate::empire_history::append(
                    tx,
                    m.player,
                    format!("alliance:{source}:join"),
                    "AllianceJoined",
                    at,
                    serde_json::json!({"alliance":new.id,"name":new.name,"tag":new.tag}),
                    None,
                )
                .await?;
            }
            sqlx::query("INSERT INTO alliance_affiliation_history(universe,epoch,player,valid_from,alliance,tag,name) VALUES($1,$2,$3,$4,$5,$6,$7)").bind(b.universe.0).bind(b.epoch.0).bind(m.player.0).bind(at).bind(new.id).bind(&new.tag).bind(&new.name).execute(&mut **tx).await.map_err(db_error)?;
        }
    }
    Ok(chat_viewers)
}
