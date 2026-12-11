//! Alliance commands serialize on the universe's alliance lock. Record the war,
//! both rosters' deliveries, the opponent revision and the retry receipt together.
use super::*;
use std::collections::BTreeSet;

const SELECT: &str = include_str!("wars/select.sql");

fn decode(row: PgRow) -> Result<AllianceWar, StoreError> {
    let ends_at: i64 = row.try_get("ends_at").map_err(db_error)?;
    Ok(AllianceWar {
        id: row.try_get("id").map_err(db_error)?,
        declarer: WarAlliance {
            id: row.try_get("declarer").map_err(db_error)?,
            tag: row.try_get("declarer_tag").map_err(db_error)?,
            name: row.try_get("declarer_name").map_err(db_error)?,
        },
        opponent: WarAlliance {
            id: row.try_get("opponent").map_err(db_error)?,
            tag: row.try_get("opponent_tag").map_err(db_error)?,
            name: row.try_get("opponent_name").map_err(db_error)?,
        },
        declared_at: row.try_get("declared_at").map_err(db_error)?,
        starts_at: row.try_get("starts_at").map_err(db_error)?,
        ends_at,
        truce_until: ends_at + AllianceWar::TRUCE_MS,
        end_reason: row.try_get("end_reason").map_err(db_error)?,
        ended_by: row.try_get("ended_by").map_err(db_error)?,
        peace_offered_by: row.try_get("peace_offered_by").map_err(db_error)?,
    })
}

/// Directory includes current wars and declarations. Profile reads include a
/// pair's truce and use one query for all the alliances on a recruitment page.
pub(super) async fn list(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    ids: Option<&[Uuid]>,
    at: i64,
) -> Result<Vec<AllianceWar>, StoreError> {
    let since = if ids.is_some() {
        at - AllianceWar::TRUCE_MS
    } else {
        at
    };
    let rows = sqlx::query(&format!("{SELECT} AND w.ends_at>$3 AND ($4::uuid[] IS NULL OR w.declarer=ANY($4) OR w.opponent=ANY($4)) ORDER BY w.declared_at DESC,w.id"))
        .bind(u.0).bind(e.0).bind(since).bind(ids).fetch_all(&mut **tx).await.map_err(db_error)?;
    rows.into_iter().map(decode).collect()
}

fn utc(at: i64) -> String {
    chrono::DateTime::from_timestamp_millis(at).map_or_else(
        || format!("{at} ms UTC"),
        |d| d.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
    )
}

async fn declare(
    tx: &mut Tx<'_>,
    b: Binding,
    state: &AllianceState,
    opponent: Uuid,
    at: i64,
) -> Result<AllianceWar, StoreError> {
    let other: (String, String) =
        sqlx::query_as("SELECT name,tag FROM alliances WHERE universe=$1 AND epoch=$2 AND id=$3")
            .bind(b.universe.0)
            .bind(b.epoch.0)
            .bind(opponent)
            .fetch_optional(&mut **tx)
            .await
            .map_err(db_error)?
            .ok_or(StoreError::NotFound)?;
    let war = AllianceWar::declare(
        Uuid::new_v4(),
        WarAlliance {
            id: state.id,
            name: state.name.clone(),
            tag: state.tag.clone(),
        },
        WarAlliance {
            id: opponent,
            name: other.0,
            tag: other.1,
        },
        at,
    )
    .map_err(domain_error)?;
    let inserted = sqlx::query(
        "INSERT INTO alliance_wars(universe,epoch,id,declarer,opponent,declarer_name,declarer_tag,opponent_name,opponent_tag,declared_at,starts_at,ends_at)
         SELECT $1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12 WHERE NOT EXISTS(
         SELECT 1 FROM alliance_wars WHERE universe=$1 AND epoch=$2
         AND least(declarer,opponent)=least($4::uuid,$5::uuid) AND greatest(declarer,opponent)=greatest($4::uuid,$5::uuid) AND ends_at>$13)")
        .bind(b.universe.0).bind(b.epoch.0).bind(war.id).bind(state.id).bind(opponent)
        .bind(&state.name).bind(&state.tag).bind(&war.opponent.name).bind(&war.opponent.tag)
        .bind(at).bind(war.starts_at).bind(war.ends_at).bind(at-AllianceWar::TRUCE_MS)
        .execute(&mut **tx).await.map_err(db_error)?;
    if inserted.rows_affected() == 0 {
        return Err(StoreError::Conflict);
    }
    Ok(war)
}

async fn update(tx: &mut Tx<'_>, war: &AllianceWar) -> Result<(), StoreError> {
    sqlx::query("UPDATE alliance_wars SET ends_at=$2, ended_by=$3, end_reason=$4, peace_offered_by=$5 WHERE id=$1")
        .bind(war.id).bind(war.ends_at).bind(war.ended_by).bind(&war.end_reason).bind(war.peace_offered_by).execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

async fn announce(
    tx: &mut Tx<'_>,
    b: Binding,
    own: Uuid,
    war: &AllianceWar,
    body: &str,
    at: i64,
) -> Result<BTreeSet<PlayerId>, StoreError> {
    let other = war.other(own).map_err(domain_error)?.id;
    sqlx::query(
        "UPDATE alliances SET revision=revision+1 WHERE universe=$1 AND epoch=$2 AND id=$3",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(other)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    // System circulars reach every member including blocked senders and the
    // initiating officer. Each inbox receives a single unread copy.
    let players: Vec<Uuid> = sqlx::query_scalar(
        "WITH sent AS (
             INSERT INTO alliance_circulars(id,universe,epoch,alliance,alliance_name,alliance_tag,sender,body,sent_at,automated)
             SELECT gen_random_uuid(),universe,epoch,id,name,tag,$5,$6,$7,true FROM alliances
             WHERE universe=$1 AND epoch=$2 AND id IN ($3,$4)
             RETURNING id,alliance)
         INSERT INTO alliance_circular_recipients(circular,player)
         SELECT s.id,m.player FROM sent s JOIN alliance_memberships m ON m.alliance=s.alliance
         RETURNING player")
        .bind(b.universe.0).bind(b.epoch.0).bind(own).bind(other).bind(b.player.0).bind(body).bind(at)
        .fetch_all(&mut **tx).await.map_err(db_error)?;
    Ok(players.into_iter().map(PlayerId).collect())
}

pub(super) async fn command(
    tx: &mut Tx<'_>,
    b: Binding,
    state: &AllianceState,
    action: &AllianceAction,
    at: i64,
    press_enabled: bool,
) -> Result<BTreeSet<PlayerId>, StoreError> {
    use AllianceAction::*;
    let (war, body) = match action {
        DeclareWar { opponent, .. } => {
            let w = declare(tx, b, state, *opponent, at).await?;
            let body = format!(
                "[{}] declared war on [{}]. The war starts at {} and runs until {} unless it ends earlier.",
                w.declarer.tag,
                w.opponent.tag,
                utc(w.starts_at),
                utc(w.ends_at)
            );
            if press_enabled {
                sqlx::query("INSERT INTO press_war_declarations(war,body) VALUES ($1,$2)")
                    .bind(w.id)
                    .bind(&body)
                    .execute(&mut **tx)
                    .await
                    .map_err(db_error)?;
                crate::press_evidence::record_war(tx, b.universe, b.epoch, &w, at).await?;
            }
            (w, body)
        }
        OfferPeace { war, .. }
        | AcceptPeace { war, .. }
        | DeclinePeace { war, .. }
        | SurrenderWar { war, .. } => {
            let row = sqlx::query(&format!(
                "{SELECT} AND w.id=$3 AND $4 IN(w.declarer,w.opponent)"
            ))
            .bind(b.universe.0)
            .bind(b.epoch.0)
            .bind(war)
            .bind(state.id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(db_error)?
            .ok_or(StoreError::NotFound)?;
            let mut w = decode(row)?;
            w.negotiate(action, at).map_err(domain_error)?;
            update(tx, &w).await?;
            let other = w.other(state.id).map_err(domain_error)?;
            let body = match action {
                OfferPeace { .. } => format!(
                    "[{}] offered peace to [{}]. The war continues until the offer is accepted or the war ends.",
                    state.tag, other.tag
                ),
                DeclinePeace { .. } => format!(
                    "[{}] declined the peace offer from [{}]. The war continues.",
                    state.tag, other.tag
                ),
                AcceptPeace { .. } => format!(
                    "[{}] accepted peace with [{}]. The war has ended. The truce lasts until {}.",
                    state.tag,
                    other.tag,
                    utc(w.truce_until)
                ),
                _ => format!(
                    "[{}] surrendered to [{}]. The war has ended. The truce lasts until {}.",
                    state.tag,
                    other.tag,
                    utc(w.truce_until)
                ),
            };
            (w, body)
        }
        _ => return Ok(BTreeSet::new()),
    };
    announce(tx, b, state.id, &war, &body, at).await
}

pub(crate) async fn disband(
    tx: &mut Tx<'_>,
    b: Binding,
    id: Uuid,
    at: i64,
) -> Result<BTreeSet<PlayerId>, StoreError> {
    let rows = sqlx::query(&format!(
        "{SELECT} AND $3 IN(w.declarer,w.opponent) AND w.end_reason IS NULL AND w.ends_at>$4"
    ))
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(id)
    .bind(at)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    let mut recipients = BTreeSet::new();
    for row in rows {
        let mut war = decode(row)?;
        war.disband(id, at).map_err(domain_error)?;
        update(tx, &war).await?;
        let body = format!(
            "The war between [{}] and [{}] has ended because an alliance disbanded.",
            war.declarer.tag, war.opponent.tag
        );
        recipients.extend(announce(tx, b, id, &war, &body, at).await?);
    }
    Ok(recipients)
}

/// An arrival or departure changes Galaxy and player-profile relations for the
/// player and every opposing roster. The allowance for fleets in flight never
/// identifies the empire as a current enemy.
pub(crate) async fn membership_viewers(
    tx: &mut Tx<'_>,
    b: Binding,
    alliance: Uuid,
    player: PlayerId,
    at: i64,
) -> Result<BTreeSet<PlayerId>, StoreError> {
    let opponents: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT m.player FROM alliance_wars w JOIN alliance_memberships m
           ON m.universe=w.universe AND m.epoch=w.epoch
           AND m.alliance=CASE WHEN w.declarer=$3 THEN w.opponent ELSE w.declarer END
         WHERE w.universe=$1 AND w.epoch=$2 AND $3 IN(w.declarer,w.opponent) AND w.ends_at>$4",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(alliance)
    .bind(at)
    .fetch_all(&mut **tx)
    .await
    .map_err(db_error)?;
    let mut viewers: BTreeSet<_> = opponents.into_iter().map(PlayerId).collect();
    if !viewers.is_empty() {
        viewers.insert(player);
    }
    Ok(viewers)
}
