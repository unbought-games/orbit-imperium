use super::*;
use std::collections::BTreeSet;

/// Resolve every target under the social transaction lock. A failed ownership
/// check rolls back every preceding set update and the command receipt.
pub(super) async fn apply(
    tx: &mut Tx<'_>,
    b: Binding,
    targets: &[InboxMoveTarget],
    archive: bool,
    at: i64,
) -> Result<(), StoreError> {
    let mut reports = BTreeSet::new();
    let mut conversations = BTreeSet::new();
    let mut circulars = BTreeSet::new();
    let mut notices = BTreeSet::new();
    for target in targets {
        match *target {
            InboxMoveTarget::Report { report } => {
                reports.insert(report.0);
            }
            InboxMoveTarget::Conversation { player, message } => {
                conversations.insert((player.0, message));
            }
            InboxMoveTarget::Circular { circular } => {
                circulars.insert(circular);
            }
            InboxMoveTarget::PressNotice { notice } => {
                notices.insert(notice);
            }
        }
    }
    if !reports.is_empty() {
        let ids: Vec<_> = reports.into_iter().collect();
        let rows: Vec<(Uuid, bool)> = sqlx::query_as("SELECT p.report,p.starred FROM mission_report_recipients p JOIN mission_reports r ON p.report=r.id WHERE r.universe=$1 AND p.recipient=$2 AND p.report=ANY($3) ORDER BY p.report FOR UPDATE OF p")
            .bind(b.universe.0).bind(b.player.0).bind(&ids).fetch_all(&mut **tx).await.map_err(db_error)?;
        if rows.len() != ids.len() {
            return Err(StoreError::NotFound);
        }
        if archive && rows.iter().any(|(_, starred)| *starred) {
            return Err(StoreError::Conflict);
        }
        sqlx::query("UPDATE mission_report_recipients SET hidden=$3 WHERE report=ANY($1) AND recipient=$2 AND hidden<>$3")
            .bind(&ids).bind(b.player.0).bind(archive).execute(&mut **tx).await.map_err(db_error)?;
    }
    if !conversations.is_empty() {
        let (players, messages): (Vec<_>, Vec<_>) = conversations.into_iter().unzip();
        let matched: i64 = sqlx::query_scalar("
            WITH selected AS (
                SELECT c.id,m.sequence FROM unnest($4::uuid[], $5::uuid[]) t(peer,message)
                JOIN conversations c ON c.universe=$1 AND c.epoch=$2 AND c.player_low=LEAST($3,t.peer) AND c.player_high=GREATEST($3,t.peer)
                JOIN conversation_messages m ON m.conversation=c.id AND m.id=t.message
            ), archived AS (
                INSERT INTO conversation_player_state(conversation,player,hidden_through_sequence)
                SELECT id,$3,MAX(sequence) FROM selected WHERE $6 GROUP BY id ORDER BY id
                ON CONFLICT(conversation,player) DO UPDATE SET hidden_through_sequence=EXCLUDED.hidden_through_sequence
                WHERE conversation_player_state.hidden_through_sequence < EXCLUDED.hidden_through_sequence
            ), restored AS (
                UPDATE conversation_player_state s SET hidden_through_sequence=0 FROM selected t
                WHERE NOT $6 AND s.conversation=t.id AND s.player=$3 AND s.hidden_through_sequence=t.sequence
            ) SELECT count(*) FROM selected")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(&players).bind(&messages).bind(archive)
            .fetch_one(&mut **tx).await.map_err(db_error)?;
        if matched != players.len() as i64 {
            return Err(StoreError::NotFound);
        }
    }
    if !circulars.is_empty() {
        let ids: Vec<_> = circulars.into_iter().collect();
        let rows = sqlx::query("UPDATE alliance_circular_recipients r SET hidden_at=CASE WHEN $5 THEN COALESCE(hidden_at,$6) END FROM alliance_circulars c WHERE r.circular=c.id AND c.universe=$1 AND c.epoch=$2 AND r.player=$3 AND r.circular=ANY($4)")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(&ids).bind(archive).bind(at).execute(&mut **tx).await.map_err(db_error)?;
        if rows.rows_affected() != ids.len() as u64 {
            return Err(StoreError::NotFound);
        }
    }
    if !notices.is_empty() {
        let ids: Vec<_> = notices.into_iter().collect();
        let rows = sqlx::query("UPDATE press_notices SET archived_at=CASE WHEN $5 THEN COALESCE(archived_at,GREATEST(at_ms,$6)) END WHERE universe=$1 AND epoch=$2 AND player=$3 AND id=ANY($4)")
            .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(&ids).bind(archive).bind(at).execute(&mut **tx).await.map_err(db_error)?;
        if rows.rows_affected() != ids.len() as u64 {
            return Err(StoreError::NotFound);
        }
    }
    Ok(())
}
