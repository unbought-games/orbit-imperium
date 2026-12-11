use crate::{PgStore, StoreError, db_error, ordering::Tx};
use orbit_engine::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const ALL_DOMAINS: &[&str] = &[
    "ships",
    "inventory",
    "bodies",
    "buildings",
    "research",
    "cargo",
    "alliance",
];

pub(super) async fn enabled(
    tx: &mut Tx<'_>,
    universe: UniverseId,
    epoch: Epoch,
) -> Result<bool, StoreError> {
    Ok(sqlx::query_scalar::<_,bool>("SELECT earn_enabled FROM achievement_seasons WHERE universe=$1 AND epoch=$2 AND earn_enabled FOR SHARE")
        .bind(universe.0).bind(epoch.0).fetch_optional(&mut **tx).await.map_err(db_error)?.is_some())
}

#[derive(serde::Deserialize)]
struct RuleVersion {
    id: String,
    revision: Option<i32>,
}

static RULE_VERSIONS: std::sync::LazyLock<BTreeMap<String, i32>> = std::sync::LazyLock::new(|| {
    serde_json::from_str::<Vec<RuleVersion>>(super::DEFINITIONS)
        .expect("bundled achievement catalog")
        .into_iter()
        .map(|rule| (rule.id, rule.revision.unwrap_or(1)))
        .collect()
});

#[derive(serde::Serialize)]
pub(super) struct Grant {
    pub player: PlayerId,
    pub id: String,
    revision: Option<i32>,
    pub evidence: Value,
}

impl Grant {
    pub(super) fn new(player: PlayerId, id: impl Into<String>, evidence: Value) -> Self {
        let id = id.into();
        Self {
            player,
            revision: RULE_VERSIONS.get(&id).copied(),
            id,
            evidence,
        }
    }
}

pub(super) async fn write(
    tx: &mut Tx<'_>,
    universe: UniverseId,
    epoch: Epoch,
    at: Timestamp,
    grants: &[Grant],
) -> Result<u64, StoreError> {
    if grants.is_empty() {
        return Ok(0);
    }
    sqlx::query("INSERT INTO achievement_earnings(achievement_id,profile,universe,epoch,player,earned_at,points,definition_revision,evidence)
        SELECT a.id,p.profile,p.universe,p.epoch,p.player,to_timestamp($3::bigint/1000.0),a.points,a.revision,g.evidence
        FROM jsonb_to_recordset($4) g(player uuid,id text,revision integer,evidence jsonb)
        JOIN empire_profiles p ON p.player=g.player AND p.universe=$1 AND p.epoch=$2
        JOIN achievements a ON a.id=g.id AND a.revision=g.revision
        WHERE NOT EXISTS (SELECT FROM achievement_earnings e WHERE
            (e.profile,e.universe,e.epoch,e.achievement_id)=(p.profile,p.universe,p.epoch,a.id))
        ORDER BY p.profile,a.id ON CONFLICT(profile,universe,epoch,achievement_id) DO NOTHING")
        .bind(universe.0).bind(epoch.0).bind(at).bind(sqlx::types::Json(grants)).execute(&mut **tx).await
        .map(|r|r.rows_affected()).map_err(db_error)
}

type Changes = BTreeMap<PlayerId, BTreeSet<&'static str>>;

fn cargo_total(resources: Resources) -> i128 {
    resources.values().into_iter().map(i128::from).sum()
}

fn changed_holdings(s: &GameState, c: &ChangeSet) -> Changes {
    let mut changed = Changes::new();
    for body in &c.bodies {
        let previous = s.bodies.get(&body.id);
        if previous.is_none() {
            changed.entry(body.owner).or_default().insert("bodies");
        }
        if previous.is_none_or(|old| old.levels != body.levels) {
            changed.entry(body.owner).or_default().insert("buildings");
        }
    }
    // Ownership thresholds can only be crossed on a gain. A mission launch
    // merely moves hulls from inventory into a fleet. Returning hulls also
    // matter to body-local rules such as Fleet Museum.
    for inv in &c.inventories {
        let previous = s
            .inventories
            .iter()
            .find(|old| old.body == inv.body && old.owner == inv.owner && old.item == inv.item);
        if inv.count <= previous.map_or(0, |old| old.count) {
            continue;
        }
        let domains = changed.entry(inv.owner).or_default();
        domains.insert("inventory");
        if matches!(inv.item, ManufacturedItem::Ship(_)) {
            domains.insert("ships");
        }
    }
    for r in &c.research {
        changed.entry(r.owner).or_default().insert("research");
    }
    for fleet in &c.fleets {
        let flying = fleet.status != FleetStatus::Completed;
        let before = s
            .fleets
            .get(&fleet.id)
            .filter(|f| f.status != FleetStatus::Completed);
        if flying && cargo_total(fleet.payload) > before.map_or(0, |f| cargo_total(f.payload)) {
            changed.entry(fleet.owner).or_default().insert("cargo");
        }
    }
    if let (Some(before), Some(after)) = (&s.world, &c.world) {
        for fleet in after
            .records
            .fleets
            .values()
            .filter(|f| matches!(f.leg, MissionLeg::Outbound | MissionLeg::Returning))
        {
            let old = before
                .records
                .fleets
                .get(&fleet.id)
                .filter(|f| matches!(f.leg, MissionLeg::Outbound | MissionLeg::Returning));
            if cargo_total(fleet.cargo) > old.map_or(0, |f| cargo_total(f.cargo)) {
                changed.entry(fleet.owner).or_default().insert("cargo");
            }
        }
    }
    changed
}

async fn lock_players(
    tx: &mut Tx<'_>,
    universe: UniverseId,
    epoch: Epoch,
    players: &[PlayerId],
) -> Result<(), StoreError> {
    // Independent shipyards may cross an empire-wide threshold together. The
    // waiter takes its holdings snapshot after the first transaction commits.
    sqlx::query("SELECT player FROM empire_profiles WHERE universe=$1 AND epoch=$2 AND player=ANY($3) ORDER BY player FOR NO KEY UPDATE")
        .bind(universe.0).bind(epoch.0).bind(players.iter().map(|p|p.0).collect::<Vec<_>>()).fetch_all(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

async fn holdings(
    tx: &mut Tx<'_>,
    universe: UniverseId,
    player: PlayerId,
    domains: &[&str],
    evidence: &Value,
) -> Result<Vec<Grant>, StoreError> {
    let ids: Vec<String> = sqlx::query_scalar(include_str!("holdings.sql"))
        .bind(universe.0)
        .bind(player.0)
        .bind(domains)
        .fetch_all(&mut **tx)
        .await
        .map_err(db_error)?;
    Ok(ids
        .into_iter()
        .map(|id| Grant::new(player, id, evidence.clone()))
        .collect())
}

pub(crate) async fn capture(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    s: &GameState,
    c: &ChangeSet,
    rules: &Ruleset,
) -> Result<(), StoreError> {
    if !enabled(tx, i.universe, i.epoch).await? {
        return Ok(());
    }
    let changes = changed_holdings(s, c);
    let mut players = c.affected_viewers.clone();
    players.extend(changes.keys().copied());
    if let Actor::Player(p) = i.actor {
        players.insert(p);
    }
    let mut grants = Vec::new();
    lock_players(
        tx,
        i.universe,
        i.epoch,
        &players.into_iter().collect::<Vec<_>>(),
    )
    .await?;
    let evidence = json!({"source":"holdings","input":i.id});
    for (player, domains) in changes {
        grants.extend(
            holdings(
                tx,
                i.universe,
                player,
                &domains.into_iter().collect::<Vec<_>>(),
                &evidence,
            )
            .await?,
        );
    }
    super::docks::capture(tx, i, s, c, &mut grants).await?;
    super::battles::capture(tx, i, s, c, rules, &mut grants).await?;
    super::logistics::capture(tx, i, s, c, rules, &mut grants).await?;
    super::intelligence::capture(tx, i, s, c, rules, &mut grants).await?;
    super::shortage::capture(tx, i, s, c, rules, &mut grants).await?;
    write(tx, i.universe, i.epoch, i.at, &grants).await?;
    Ok(())
}

pub(crate) async fn on_enrollment(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    p: PlayerId,
    at: Timestamp,
) -> Result<(), StoreError> {
    if enabled(tx, u, e).await? {
        let grants = holdings(tx, u, p, ALL_DOMAINS, &json!({"source":"enrollment"})).await?;
        write(tx, u, e, at, &grants).await?;
    }
    Ok(())
}

pub(crate) async fn alliance_join(
    tx: &mut Tx<'_>,
    u: UniverseId,
    e: Epoch,
    at: Timestamp,
    members: &[PlayerId],
    alliance: uuid::Uuid,
) -> Result<(), StoreError> {
    if members.len() >= 2 && enabled(tx, u, e).await? {
        let grants: Vec<_> = members
            .iter()
            .map(|p| Grant::new(*p, "company", json!({"alliance":alliance})))
            .collect();
        write(tx, u, e, at, &grants).await?;
    }
    Ok(())
}

impl PgStore {
    /// Explicit, replay-safe reconciliation from present holdings. The observation
    /// time is when the evidence was read, never a guessed construction date.
    pub async fn reconcile_achievement_holdings(
        &self,
        u: UniverseId,
        e: Epoch,
        p: PlayerId,
    ) -> Result<u64, StoreError> {
        let mut tx = self.begin_tx(&self.pool).await?;
        if !enabled(&mut tx, u, e).await? {
            return Ok(0);
        }
        let member:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM universe_memberships m JOIN universes u ON u.id=m.universe WHERE u.id=$1 AND u.epoch=$2 AND m.player=$3)")
            .bind(u.0).bind(e.0).bind(p.0).fetch_one(&mut *tx).await.map_err(db_error)?;
        if !member {
            return Err(StoreError::NotFound);
        }
        lock_players(&mut tx, u, e, &[p]).await?;
        let at = crate::ordering::now(&mut tx).await?;
        let grants = holdings(
            &mut tx,
            u,
            p,
            ALL_DOMAINS,
            &json!({"source":"historical_holdings"}),
        )
        .await?;
        let n = write(&mut tx, u, e, at, &grants).await?;
        tx.commit().await.map_err(db_error)?;
        Ok(n)
    }
}

/// Store only the identity and facts needed to join a later gameplay transition.
pub(super) async fn observe(
    tx: &mut Tx<'_>,
    i: &OrderedInput,
    kind: &str,
    player: PlayerId,
    object: uuid::Uuid,
    facts: Value,
) -> Result<(), StoreError> {
    sqlx::query("INSERT INTO achievement_observations(universe,epoch,input,kind,player,object,at_ms,phase,sequence,facts)
        VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT DO NOTHING")
        .bind(i.universe.0).bind(i.epoch.0).bind(i.id.0).bind(kind).bind(player.0).bind(object).bind(i.at).bind(i.phase).bind(i.sequence).bind(facts)
        .execute(&mut **tx).await.map_err(db_error)?;
    Ok(())
}

impl PgStore {
    /// Pin an explicit operator selection to the current epoch. A reset must
    /// never enroll the replacement universe through a stale launch command.
    pub async fn enable_achievement_earning(
        &self,
        u: UniverseId,
        e: Epoch,
    ) -> Result<(), StoreError> {
        let mut tx = self.begin_tx(&self.pool).await?;
        let live = sqlx::query_scalar::<_, uuid::Uuid>(
            "SELECT epoch FROM universes WHERE id=$1 FOR SHARE",
        )
        .bind(u.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?;
        if live != Some(e.0) {
            return Err(StoreError::NotFound);
        }
        sqlx::query("INSERT INTO achievement_seasons(universe,epoch,earn_enabled) VALUES($1,$2,true)
            ON CONFLICT(universe,epoch) DO UPDATE SET earn_enabled=true WHERE NOT achievement_seasons.earn_enabled")
            .bind(u.0).bind(e.0).execute(&mut *tx).await.map_err(db_error)?;
        tx.commit().await.map_err(db_error)
    }
}
