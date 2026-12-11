use crate::{PgStore, db_error};
use orbit_application::*;
use orbit_engine::ReportId;
use sqlx::{Postgres, Transaction};

type CurrentAllianceRow = (
    uuid::Uuid,
    uuid::Uuid,
    String,
    String,
    Option<sqlx::types::Json<AllianceVisualIdentity>>,
);

impl PgStore {
    pub(crate) async fn read_player_alliances(
        &self,
        binding: Binding,
        players: Vec<PlayerId>,
    ) -> Result<PublicPlayerAlliances, StoreError> {
        let mut tx = crate::snapshots::begin(self, self.read_pool()?).await?;
        crate::binding::check_read(&mut tx, binding).await?;
        let at = crate::ordering::now(&mut tx).await?;
        let mut participants = players.clone();
        participants.push(binding.player);
        let relations = crate::world::war_relations(
            &mut tx,
            binding.universe,
            binding.epoch,
            &participants,
            at,
            at,
        )
        .await?;
        let ids: Vec<_> = players.into_iter().map(|p| p.0).collect();
        let rows: Vec<CurrentAllianceRow> = sqlx::query_as(
            "SELECT m.player,a.id,a.tag,a.name,(SELECT identity FROM alliance_presentation p WHERE p.alliance=a.id AND p.schema_version=1) FROM alliance_memberships m JOIN alliances a ON a.id=m.alliance AND a.universe=m.universe AND a.epoch=m.epoch JOIN universe_memberships u ON u.universe=m.universe AND u.player=m.player WHERE m.universe=$1 AND m.epoch=$2 AND m.player=ANY($3)",
        ).bind(binding.universe.0).bind(binding.epoch.0).bind(ids)
            .fetch_all(&mut *tx).await.map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|(player, id, tag, name, visual)| {
                (
                    PlayerId(player),
                    AllianceIdentity {
                        war_with_viewer: relations
                            .war_with_viewer(binding.player, PlayerId(player), at)
                            .map(|war| orbit_engine::WarWindow {
                                starts_at: war.starts_at,
                                ends_at: war.ends_at,
                            }),
                        visual_identity: Some(visual.map(|j| j.0).unwrap_or_default()),
                        id,
                        universe: binding.universe,
                        tag,
                        name,
                    },
                )
            })
            .collect())
    }
}

pub(crate) async fn capture_report_alliances(
    tx: &mut Transaction<'_, Postgres>,
    universe: UniverseId,
    report: ReportId,
    at: i64,
    players: Vec<PlayerId>,
) -> Result<(), StoreError> {
    let ids: Vec<_> = players.into_iter().map(|p| p.0).collect();
    let rows: Vec<(uuid::Uuid, uuid::Uuid, String, String)> = sqlx::query_as(
        "SELECT h.player,h.alliance,h.tag,h.name FROM alliance_affiliation_history h JOIN universes u ON u.id=h.universe AND u.epoch=h.epoch WHERE h.universe=$1 AND h.player=ANY($2) AND h.valid_from<=$3 AND (h.valid_until IS NULL OR h.valid_until>$3)",
    ).bind(universe.0).bind(ids).bind(at).fetch_all(&mut **tx).await.map_err(db_error)?;
    let identities: PublicPlayerAlliances = rows
        .into_iter()
        .map(|(player, id, tag, name)| {
            (
                PlayerId(player),
                AllianceIdentity {
                    war_with_viewer: None,
                    visual_identity: None,
                    id,
                    universe,
                    tag,
                    name,
                },
            )
        })
        .collect();
    sqlx::query("INSERT INTO mission_report_alliances(report,identities) VALUES($1,$2)")
        .bind(report.0)
        .bind(sqlx::types::Json(identities))
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(())
}
