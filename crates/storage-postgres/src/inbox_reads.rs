use crate::{
    db_error,
    ordering::{Tx, now},
};
use orbit_application::{Binding, InboxReadTarget, StoreError};
use orbit_engine::ReportId;
use serde::Serialize;
use std::collections::BTreeSet;
use uuid::Uuid;

#[derive(Default, Serialize)]
pub(crate) struct Selection {
    pub reports: BTreeSet<ReportId>,
    conversations: BTreeSet<(Uuid, Uuid)>,
    circulars: BTreeSet<Uuid>,
    applications: BTreeSet<Uuid>,
    pub notices: BTreeSet<Uuid>,
}

impl Selection {
    pub fn from_targets(targets: &[InboxReadTarget]) -> Result<Self, StoreError> {
        if !(1..=10_000).contains(&targets.len()) {
            return Err(StoreError::Conflict);
        }
        let mut selection = Self::default();
        for target in targets {
            match *target {
                InboxReadTarget::ReadReport { report } => {
                    selection.reports.insert(report);
                }
                InboxReadTarget::Read { player, message } => {
                    selection.conversations.insert((player.0, message));
                }
                InboxReadTarget::ReadCircular { circular } => {
                    selection.circulars.insert(circular);
                }
                InboxReadTarget::ReadApplication { application } => {
                    selection.applications.insert(application);
                }
                InboxReadTarget::ReadPressNotice { notice } => {
                    selection.notices.insert(notice);
                }
            }
        }
        Ok(selection)
    }

    pub async fn apply(self, tx: &mut Tx<'_>, b: Binding) -> Result<bool, StoreError> {
        let mut changed = false;
        if !self.conversations.is_empty() {
            let (peers, messages): (Vec<_>, Vec<_>) = self.conversations.into_iter().unzip();
            let (matched, updated): (i64, i64) = sqlx::query_as("
                WITH selected AS (
                    SELECT c.id, m.sequence FROM unnest($4::uuid[], $5::uuid[]) t(peer, message)
                    JOIN conversations c ON c.universe=$1 AND c.epoch=$2
                        AND c.player_low=LEAST($3,t.peer) AND c.player_high=GREATEST($3,t.peer)
                    JOIN conversation_messages m ON m.conversation=c.id AND m.id=t.message
                ), updated AS (
                    INSERT INTO conversation_player_state(conversation, player, last_read_sequence, hidden_through_sequence)
                    SELECT id, $3, MAX(sequence), 0 FROM selected GROUP BY id ORDER BY id
                    ON CONFLICT (conversation, player) DO UPDATE SET last_read_sequence=EXCLUDED.last_read_sequence
                    WHERE conversation_player_state.last_read_sequence < EXCLUDED.last_read_sequence RETURNING 1
                ) SELECT (SELECT count(*) FROM selected), (SELECT count(*) FROM updated)")
                .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(&peers).bind(&messages)
                .fetch_one(&mut **tx).await.map_err(db_error)?;
            if matched != peers.len() as i64 {
                return Err(StoreError::NotFound);
            }
            changed |= updated > 0;
        }
        let at = now(tx).await?;
        if !self.circulars.is_empty() {
            let ids: Vec<_> = self.circulars.into_iter().collect();
            let (matched, updated): (i64, i64) = sqlx::query_as("
                WITH selected AS (
                    SELECT r.circular FROM alliance_circular_recipients r JOIN alliance_circulars c ON c.id=r.circular
                    WHERE c.universe=$1 AND c.epoch=$2 AND r.player=$3 AND c.id=ANY($4)
                ), updated AS (
                    UPDATE alliance_circular_recipients r SET read_at=$5 FROM selected s
                    WHERE r.player=$3 AND r.circular=s.circular AND r.read_at IS NULL RETURNING 1
                ) SELECT (SELECT count(*) FROM selected), (SELECT count(*) FROM updated)")
                .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(&ids).bind(at)
                .fetch_one(&mut **tx).await.map_err(db_error)?;
            if matched != ids.len() as i64 {
                return Err(StoreError::NotFound);
            }
            changed |= updated > 0;
        }
        if !self.applications.is_empty() {
            // Notices can disappear when another reviewer processes the application.
            let updated = sqlx::query(
                "
                UPDATE alliance_applications a SET notice_read_by=array_append(a.notice_read_by,$3)
                FROM alliance_memberships m WHERE m.universe=$1 AND m.epoch=$2 AND m.player=$3
                AND a.alliance=m.alliance AND a.id=ANY($4) AND $3=ANY(a.notified_reviewers)
                AND NOT ($3=ANY(a.notice_read_by))",
            )
            .bind(b.universe.0)
            .bind(b.epoch.0)
            .bind(b.player.0)
            .bind(self.applications.into_iter().collect::<Vec<_>>())
            .execute(&mut **tx)
            .await
            .map_err(db_error)?;
            changed |= updated.rows_affected() > 0;
        }
        if !self.notices.is_empty() {
            let ids: Vec<_> = self.notices.into_iter().collect();
            let (matched, updated): (i64, i64) = sqlx::query_as("
                WITH selected AS (
                    SELECT id FROM press_notices WHERE universe=$1 AND epoch=$2 AND player=$3 AND id=ANY($4)
                    ORDER BY id FOR UPDATE
                ), updated AS (
                    UPDATE press_notices n SET read_at=GREATEST(n.at_ms,$5) FROM selected s
                    WHERE n.id=s.id AND n.read_at IS NULL RETURNING 1
                ) SELECT (SELECT count(*) FROM selected), (SELECT count(*) FROM updated)")
                .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(&ids).bind(at)
                .fetch_one(&mut **tx).await.map_err(db_error)?;
            if matched != ids.len() as i64 {
                return Err(StoreError::NotFound);
            }
            changed |= updated > 0;
        }
        Ok(changed)
    }
}
