//! A separate schedule over Sunday's installed world. The campaign never
//! advances the opening beat or creates another faction.
use crate::{PgStore, db_error, opening_worker::command_id, ordering::Tx};
use orbit_application::*;
use orbit_engine::*;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
mod orders;
mod pilots;
mod service;
type Result<T> = std::result::Result<T, WorldEditError>;

fn context(binding: Binding) -> QueryContext {
    QueryContext {
        binding,
        request_id: Uuid::new_v4(),
    }
}

impl PgStore {
    pub async fn recruitment_status(&self, u: UniverseId, e: Epoch) -> Result<Value> {
        Ok(sqlx::query_scalar("SELECT jsonb_build_object('active',s001_recruiting($1,$2),
            'schedule',(SELECT to_jsonb(c) FROM s001_recruitment c WHERE (universe,epoch)=($1,$2)),
            'invitations',(SELECT count(message) FROM s001_invitations WHERE (universe,epoch)=($1,$2)),
            'pilots',(SELECT jsonb_agg(jsonb_build_object('duty',r.duty,'player',r.player,'fallback',r.fallback,
                'joined_at',r.joined_at,'announced_at',r.announced_at,'fleet',r.fleet,'rejected',r.rejected,
                'leg',f.data->>'leg','arrival',(f.data->>'due_at')::bigint,'delivered',EXISTS(SELECT FROM mission_reports
                WHERE universe=$1 AND kind='Delivered' AND data->>'fleet'=r.fleet::text)))
                FROM s001_recruits r LEFT JOIN mission_fleets f ON f.id=r.fleet WHERE (r.universe,r.epoch)=($1,$2)))
                FROM universes WHERE (id,epoch)=($1,$2)").bind(u.0).bind(e.0).fetch_one(&self.pool).await?)
    }

    pub async fn stop_recruitment(&self, u: UniverseId, e: Epoch) -> Result<()> {
        sqlx::query_scalar::<_, bool>(
            "UPDATE s001_recruitment SET stopped=true WHERE (universe,epoch)=($1,$2)
            AND EXISTS(SELECT FROM universes WHERE (id,epoch)=($1,$2)) RETURNING stopped",
        )
        .bind(u.0)
        .bind(e.0)
        .fetch_one(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn run_recruitment(&self) -> Result<()> {
        let active: Vec<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT universe,epoch FROM s001_recruitment WHERE s001_recruiting(universe,epoch)",
        )
        .fetch_all(&self.pool)
        .await?;
        for (u, e) in active {
            if let Err(error) = self.advance_recruitment(UniverseId(u), Epoch(e)).await {
                orbit_application::orbit_log!(WARN,event="recruitment_step_failed",universe=%u,epoch=%e,error_code=%error);
            }
        }
        Ok(())
    }

    pub async fn advance_recruitment(&self, u: UniverseId, e: Epoch) -> Result<()> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let Some(row)=sqlx::query("SELECT c.opened_at,s.alliance,s.recruiter,m.account,a.name,a.tag,a.revision,
            v.galaxy,v.system,v.position,o.vigil_ms FROM s001_recruitment c JOIN s001_opening o USING(universe,epoch)
            JOIN s001_opening_bell s USING(universe,epoch) JOIN universe_memberships m ON (m.universe,m.player)=(s.universe,s.recruiter)
            JOIN alliances a ON (a.universe,a.epoch,a.id,a.leader)=(s.universe,s.epoch,s.alliance,s.recruiter)
            JOIN bodies v ON (v.universe,v.id,v.owner)=(s.universe,s.vigil,s.recruiter)
            WHERE (c.universe,c.epoch)=($1,$2) AND s001_recruiting($1,$2)")
            .bind(u.0).bind(e.0).fetch_optional(&mut *tx).await? else{return Ok(())};
        let sender = Binding {
            universe: u,
            epoch: e,
            player: PlayerId(row.try_get("recruiter")?),
            account: AccountId(row.try_get("account")?),
        };
        let alliance: Uuid = row.try_get("alliance")?;
        let id = command_id(&mut tx).await?;
        tx.commit().await?;
        if row.try_get::<Option<i64>, _>("opened_at")?.is_none() {
            let (g, s, p): (i32, i32, i32) = (
                row.try_get("galaxy")?,
                row.try_get("system")?,
                row.try_get("position")?,
            );
            let action = AllianceAction::Update {
                alliance,
                name: row.try_get("name")?,
                tag: row.try_get("tag")?,
                recruitment: AllianceRecruitment::Open,
                public_text: format!(
                    "Vigil [{g}:{s}:{p}]\n\nIf we can follow the wreckage back to them, what makes you think they can’t follow us?\n\nWe’re human captains sworn to stop the crossing. Join us to fight other human empires, guard our salvagers or bring fuel to Vigil. You can leave through Membership at any time."
                ),
            };
            self.commit_campaign_alliance(
                AllianceCommandRequest {
                    context: context(sender),
                    command_id: id,
                    expected_revision: Some(row.try_get::<i64, _>("revision")? as u64),
                    action,
                },
                true,
            )
            .await?;
        }
        self.invite(sender, alliance, row.try_get("vigil_ms")?)
            .await?;
        for duty in ["fuel", "guard"] {
            if let Err(error) = self.pilot_step(sender, alliance, duty).await {
                orbit_application::orbit_log!(WARN,event="recruitment_pilot_failed",universe=%u,duty=%duty,error_code=%error);
            }
        }
        Ok(())
    }

    async fn invite(&self, b: Binding, alliance: Uuid, since: i64) -> Result<()> {
        let (u, e) = (b.universe.0, b.epoch.0);
        let mut tx = self.begin_tx(&self.pool).await?;
        if !active(&mut tx, b).await? {
            return Ok(());
        }
        let rows = sqlx::query(include_str!("evidence.sql"))
            .bind(u)
            .bind(e)
            .bind(b.player.0)
            .bind(since)
            .bind(alliance)
            .fetch_all(&mut *tx)
            .await?;
        if rows.is_empty() {
            return Ok(());
        }
        crate::social::lock(&mut tx, b).await?;
        let at = crate::ordering::now(&mut tx).await?;
        for row in rows {
            let player = PlayerId(row.try_get("player")?);
            let reason: &str = row.try_get("reason")?;
            let report: Uuid = row.try_get("id")?;
            let base: &str = row.try_get("base")?;
            let inserted = sqlx::query(
                "INSERT INTO s001_invitations(universe,epoch,player,evidence,reason)
                VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
            )
            .bind(u)
            .bind(e)
            .bind(player.0)
            .bind(report)
            .bind(reason)
            .execute(&mut *tx)
            .await?
            .rows_affected();
            if inserted == 0 || crate::social::blocked(&mut tx, b, player).await? {
                continue;
            }
            let line = if reason == "salvage" {
                "Your crew took salvage from the wreckage."
            } else {
                "Our crews met in battle."
            };
            let body = format!(
                "{line} If we can follow the wreckage back to them, what makes you think they can’t follow us?\n\nFly with the Sons of the Last Sun. We fight human captains to stop the crossing. Even one cargo of fuel helps us keep watch at Vigil.\n\n[Inspect the alliance]({base}/alliance/discover?alliance={alliance}) · [Open the mission log to decide]({base}/galaxy#salvage-log)"
            );
            let action = SocialAction::Send { player, body };
            let message = crate::social::commands::apply(&mut tx, b, &action, at).await?;
            crate::social::invalidate_social(&mut tx, b, &action, message).await?;
            sqlx::query(
                "UPDATE s001_invitations SET message=$4 WHERE (universe,epoch,player)=($1,$2,$3)",
            )
            .bind(u)
            .bind(e)
            .bind(player.0)
            .bind(message)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

async fn active(tx: &mut Tx<'_>, b: Binding) -> std::result::Result<bool, StoreError> {
    sqlx::query_scalar(
        "SELECT true FROM s001_recruitment WHERE (universe,epoch)=($1,$2)
        AND NOT stopped AND s001_recruiting($1,$2) FOR SHARE",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .fetch_optional(&mut **tx)
    .await
    .map(|v| v.unwrap_or(false))
    .map_err(db_error)
}

// Called under the ordinary alliance lock. The activation receipt or Join
// commits atomically with the membership, including the command's own receipt.
pub(crate) async fn authorize(
    tx: &mut Tx<'_>,
    q: &AllianceCommandRequest,
    at: i64,
) -> std::result::Result<(), StoreError> {
    let b = q.context.binding;
    let sql=match &q.action {
        AllianceAction::Update{..}=>"UPDATE s001_recruitment c SET opened_at=$4 FROM s001_opening_bell v
            WHERE (c.universe,c.epoch)=($1,$2) AND (v.universe,v.epoch,v.recruiter,v.alliance)=($1,$2,$3,$5)
            AND c.opened_at IS NULL AND NOT c.stopped AND s001_recruiting($1,$2)",
        AllianceAction::Join{..}=>"UPDATE s001_recruits r SET joined_at=$4,join_command=$6
            FROM s001_recruitment c JOIN s001_opening o USING(universe,epoch) JOIN s001_opening_bell v USING(universe,epoch)
            WHERE (c.universe,c.epoch,v.alliance)=($1,$2,$5) AND (r.universe,r.epoch,r.player)=($1,$2,$3)
            AND r.joined_at IS NULL AND c.opened_at IS NOT NULL
            AND EXISTS(SELECT FROM bot_participation WHERE universe=$1 AND player=$3 AND retired_at IS NULL)
            AND (r.duty='fuel' OR (s001_opening_now(o.rehearsal_ms)>=c.second_ms AND NOT EXISTS(
                SELECT FROM s001_recruits f WHERE (f.universe,f.epoch,f.duty)=($1,$2,'fuel')
                AND (f.joined_at IS NULL OR f.joined_at/86400000 >= $4::bigint/86400000))))",
        _=>return Err(StoreError::Conflict)
    };
    if matches!(q.action, AllianceAction::Join { .. }) && !active(tx, b).await? {
        return Err(StoreError::Conflict);
    }
    let mut query = sqlx::query(sql)
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(b.player.0)
        .bind(at)
        .bind(q.action.alliance_id());
    if matches!(q.action, AllianceAction::Join { .. }) {
        query = query.bind(q.command_id)
    }
    if query
        .execute(&mut **tx)
        .await
        .map_err(db_error)?
        .rows_affected()
        != 1
    {
        return Err(StoreError::Conflict);
    }
    Ok(())
}
pub(crate) use orders::check_order;
pub(crate) use service::{settle, story};
