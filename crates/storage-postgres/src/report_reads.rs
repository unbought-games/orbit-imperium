use crate::{PgStore, db_error, ordering::Tx};
use orbit_application::*;
use sqlx::Row;

impl PgStore {
    pub(crate) async fn read_inbox_selection(
        &self,
        q: ReportsReadRequest,
        social: Option<crate::inbox_reads::Selection>,
    ) -> Result<ReportsReadResult, StoreError> {
        if !self.newspaper_enabled && social.as_ref().is_some_and(|s| !s.notices.is_empty()) {
            return Err(StoreError::NotFound);
        }
        let b = q.context.binding;
        let reports: Vec<_> = q
            .reports
            .iter()
            .map(|id| id.0)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut tx = self.begin_tx(self.admission_pool()?).await?;
        if social.is_some() {
            crate::social::lock(&mut tx, b).await?;
        } else {
            crate::binding::check_read(&mut tx, b).await?;
        }
        let bot = crate::bots::lock_bot(&mut tx, b.universe, b.player)
            .await?
            .is_some();
        let intent = bot.then(|| match &social {
            Some(selection) => {
                orbit_engine::hash(
                    &serde_json::json!({"inbox_read": selection, "context": q.context}),
                )
                .0
            }
            None => orbit_engine::hash(&serde_json::json!({"report_read": q})).0,
        });
        if let Some(ref intent) = intent && let Some(row) = sqlx::query("SELECT intent_hash,response FROM bot_social_receipts WHERE universe=$1 AND player=$2 AND epoch=$3 AND request_id=$4")
            .bind(b.universe.0).bind(b.player.0).bind(b.epoch.0).bind(q.context.request_id)
            .fetch_optional(&mut *tx).await.map_err(db_error)? {
            if row.try_get::<String, _>("intent_hash").map_err(db_error)? != *intent { return Err(StoreError::Conflict); }
            return Ok(row.try_get::<sqlx::types::Json<ReportsReadResult>, _>("response").map_err(db_error)?.0);
        }
        crate::bots::charge(&mut tx, b, "report_read", q.context.request_id, true).await?;
        let changed = mark_selected_reports(&mut tx, b, &reports).await?;
        let social_changed = match social {
            Some(selection) => selection.apply(&mut tx, b).await?,
            None => false,
        };
        let revision: i64 = if changed || social_changed {
            let revision = sqlx::query_scalar("UPDATE viewer_heads SET revision=revision+1 WHERE universe=$1 AND player=$2 RETURNING revision")
                .bind(b.universe.0).bind(b.player.0).fetch_one(&mut *tx).await.map_err(db_error)?;
            crate::updates::append_view_invalidation(
                &mut tx, b.universe, b.epoch, b.player, revision,
            )
            .await?;
            revision
        } else {
            sqlx::query_scalar("SELECT revision FROM viewer_heads WHERE universe=$1 AND player=$2")
                .bind(b.universe.0)
                .bind(b.player.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_error)?
        };
        let items = selected_headers(&mut tx, b, &reports).await?;
        let result = ReportsReadResult {
            binding: b,
            request_id: q.context.request_id,
            viewer_revision: revision.to_string(),
            items,
        };
        if let Some(intent) = intent {
            sqlx::query("INSERT INTO bot_social_receipts(universe,player,epoch,request_id,intent_hash,response) VALUES($1,$2,$3,$4,$5,$6)")
                .bind(b.universe.0).bind(b.player.0).bind(b.epoch.0).bind(q.context.request_id).bind(intent).bind(sqlx::types::Json(&result))
                .execute(&mut *tx).await.map_err(db_error)?;
        }
        tx.commit().await.map_err(db_error)?;
        Ok(result)
    }
}

async fn mark_selected_reports(
    tx: &mut Tx<'_>,
    b: Binding,
    reports: &[uuid::Uuid],
) -> Result<bool, StoreError> {
    if reports.is_empty() {
        return Ok(false);
    }
    // Same lock order as report command commits and sharing. Validate the
    // entire selection before changing anything; another recipient's copy
    // of a battle report is never authorized by knowing its ID.
    let owned: Vec<uuid::Uuid> = sqlx::query_scalar("SELECT p.report FROM mission_report_recipients p JOIN mission_reports r ON r.id=p.report WHERE r.universe=$1 AND p.recipient=$2 AND p.report=ANY($3) ORDER BY p.report FOR UPDATE OF p")
            .bind(b.universe.0).bind(b.player.0).bind(reports)
            .fetch_all(&mut **tx).await.map_err(db_error)?;
    if owned != reports {
        return Err(StoreError::NotFound);
    }
    let changed = sqlx::query("UPDATE mission_report_recipients SET read=true WHERE recipient=$1 AND report=ANY($2) AND NOT read")
            .bind(b.player.0).bind(reports).execute(&mut **tx).await.map_err(db_error)?.rows_affected();
    Ok(changed > 0)
}

async fn selected_headers(
    tx: &mut Tx<'_>,
    b: Binding,
    reports: &[uuid::Uuid],
) -> Result<Vec<ReportHeader4>, StoreError> {
    if reports.is_empty() {
        return Ok(Vec::new());
    }
    // Return authoritative headers, including other preferences, so delayed
    // responses cannot overwrite newer archive/star/share state in the UI.
    let rows = sqlx::query("SELECT r.id,r.kind,r.at_ms,p.read,p.hidden,p.starred,EXISTS(SELECT 1 FROM mission_report_shares s WHERE s.report=r.id AND s.recipient=p.recipient) AS shared,COALESCE(ai.identities,'{}'::jsonb) AS alliance_identities,r.data->'payloads'->(p.recipient::text) AS preview_payload FROM mission_reports r JOIN mission_report_recipients p ON p.report=r.id LEFT JOIN mission_report_alliances ai ON ai.report=r.id WHERE r.universe=$1 AND p.recipient=$2 AND r.id=ANY($3) ORDER BY r.id")
            .bind(b.universe.0).bind(b.player.0).bind(reports)
            .fetch_all(&mut **tx).await.map_err(db_error)?;
    let rules = crate::facts::rules(tx, b.universe).await?;
    rows.iter()
        .map(|row| crate::world::header(row, &rules))
        .collect()
}
