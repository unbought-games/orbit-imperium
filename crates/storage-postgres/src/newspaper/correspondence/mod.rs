//! The existing Interview notice is the inbox thread. Private bodies live
//! outside the searchable, citable newsroom records, including player openings.
use super::*;
mod delivery;
pub(crate) use delivery::contact_tool;

pub(super) async fn mute(tx: &mut Tx<'_>, b: Binding, muted: bool) -> Result<Uuid, StoreError> {
    let statement = if muted {
        "INSERT INTO press_mutes(universe,epoch,player) VALUES($1,$2,$3) ON CONFLICT DO NOTHING"
    } else {
        "DELETE FROM press_mutes WHERE universe=$1 AND epoch=$2 AND player=$3"
    };
    sqlx::query(statement)
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.player.0)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(b.player.0)
}

pub(super) async fn decline(
    tx: &mut Tx<'_>,
    b: Binding,
    interview: Uuid,
    at: i64,
) -> Result<Uuid, StoreError> {
    sqlx::query_scalar("UPDATE press_notices SET declined_at=$5,read_at=coalesce(read_at,greatest(at_ms,$5))
        WHERE universe=$1 AND epoch=$2 AND player=$3 AND subject=$4 AND kind='Interview' RETURNING subject")
        .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(interview).bind(at)
        .fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)
}

pub(super) async fn active_author(
    tx: &mut Tx<'_>,
    b: Binding,
    clipping: Uuid,
    at: i64,
) -> Result<Option<Uuid>, StoreError> {
    sqlx::query_scalar(
        "SELECT s.id FROM press_records c JOIN press_staff s ON s.id=c.credited_staff
        AND s.universe=c.universe AND s.epoch=c.epoch AND s.dismissed_at IS NULL
        WHERE c.universe=$1 AND c.epoch=$2 AND c.id=$3 AND c.kind='Clipping' AND c.at_ms<=$4",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(clipping)
    .bind(at)
    .fetch_optional(&mut **tx)
    .await
    .map_err(db_error)
}

pub(super) async fn write_to_author(
    tx: &mut Tx<'_>,
    b: Binding,
    clipping: Uuid,
    at: i64,
    body: String,
) -> Result<Uuid, StoreError> {
    text(&body, 4000)?;
    let staff = active_author(tx, b, clipping, at)
        .await?
        .ok_or(StoreError::NotFound)?;
    let deadline = next_closes_at(tx, b, at).await?;
    let id:Uuid=sqlx::query_scalar("INSERT INTO press_personal_threads(universe,epoch,staff,player,clipping,deadline,from_player,body)
        VALUES ($1,$2,$3,$4,$5,$6,true,$7) RETURNING id")
        .bind(b.universe.0).bind(b.epoch.0).bind(staff).bind(b.player.0).bind(clipping).bind(deadline).bind(&body)
        .fetch_one(&mut **tx).await.map_err(db_error)?;
    // The author's copy is private. The player's own sent item starts read.
    sqlx::query(
        "INSERT INTO press_notices(universe,epoch,player,subject,kind,at_ms,read_at)
        VALUES($1,$2,$3,$4,'Interview',$5,$5)",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(b.player.0)
    .bind(id)
    .bind(at)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    private_mail(tx, b, id, id, staff, at, &body).await?;
    Ok(id)
}

async fn private_mail(
    tx: &mut Tx<'_>,
    b: Binding,
    id: Uuid,
    interview: Uuid,
    staff: Uuid,
    at: i64,
    body: &str,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO press_private_mail(id,universe,epoch,staff,player,interview,at_ms,body)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(id)
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(staff)
    .bind(b.player.0)
    .bind(interview)
    .bind(at)
    .bind(body)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(())
}

pub(super) async fn respond(
    tx: &mut Tx<'_>,
    b: Binding,
    interview: Uuid,
    at: i64,
    body: String,
    on_record: Option<bool>,
) -> Result<Uuid, StoreError> {
    text(&body, 4000)?;
    let u = b.universe;
    let e = b.epoch;
    let (staff,story,created,legacy):(Uuid,Option<Uuid>,i64,bool)=sqlx::query_as(
        "SELECT coalesce(t.staff,(r.data->>'staff')::uuid),(r.data->>'story')::uuid,n.at_ms,
                r.id IS NOT NULL AND NOT (r.data ? 'production')
         FROM press_notices n
         LEFT JOIN press_personal_threads t ON t.id=n.subject AND t.player=n.player AND t.universe=n.universe AND t.epoch=n.epoch
         LEFT JOIN press_records r ON r.id=n.subject AND r.kind='Interview' AND r.universe=n.universe
            AND r.epoch=n.epoch AND r.data->>'player'=n.player::text
         WHERE n.universe=$1 AND n.epoch=$2 AND n.player=$3 AND n.subject=$4 AND n.kind='Interview'
            AND (r.id IS NOT NULL OR t.id IS NOT NULL) FOR UPDATE OF n")
        .bind(u.0).bind(e.0).bind(b.player.0).bind(interview)
        .fetch_optional(&mut **tx).await.map_err(db_error)?.ok_or(StoreError::NotFound)?;
    let at = at.max(created);
    if on_record.is_none() && !legacy {
        return Err(StoreError::Conflict);
    }
    let id = if on_record.unwrap_or(true) {
        let author_name = player_name(tx, u, b.player).await?;
        insert(tx,u,e,DeskKind::Reply,at,json!({"interview":interview,"story":story,"staff":staff,"player":b.player,"author_name":author_name,"body":body,"on_record":true})).await?
    } else {
        let reply = Uuid::new_v4();
        private_mail(tx, b, reply, interview, staff, at, &body).await?;
        reply
    };
    sqlx::query(
        "UPDATE press_notices SET read_at=COALESCE(read_at,$5),declined_at=NULL
        WHERE universe=$1 AND epoch=$2 AND player=$3 AND kind='Interview' AND subject=$4",
    )
    .bind(u.0)
    .bind(e.0)
    .bind(b.player.0)
    .bind(interview)
    .bind(at)
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    Ok(id)
}
