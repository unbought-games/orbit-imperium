use crate::{PgStore, db_error};
use orbit_application::*;
use sqlx::{Row, postgres::PgRow};
use uuid::Uuid;

fn metadata(row: PgRow) -> Result<PlayerApiKey, StoreError> {
    Ok(PlayerApiKey {
        id: row.try_get("id").map_err(db_error)?,
        name: row.try_get("name").map_err(db_error)?,
        created_at: row.try_get("created_at").map_err(db_error)?,
    })
}

pub(super) async fn create_player_key(
    store: &PgStore,
    p: Principal,
    name: &str,
    digest: &str,
) -> Result<PlayerApiKey, StoreError> {
    let mut tx = store.begin_tx(store.admission_pool()?).await?;
    // Concurrent issuances share this membership lock, including the limit check.
    sqlx::query(
        "SELECT 1 FROM universe_memberships
          WHERE universe=$1 AND player=$2 AND account=$3 FOR UPDATE",
    )
    .bind(p.universe.0)
    .bind(p.player.0)
    .bind(p.account.0)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db_error)?
    .ok_or(StoreError::NotFound)?;
    let row = sqlx::query("INSERT INTO player_api_keys(id,universe,player,account,name,digest)
        SELECT $4,$1,$2,$3,$5,$6 WHERE (SELECT count(*) FROM player_api_keys WHERE universe=$1 AND player=$2 AND account=$3) < $7
        RETURNING id,name,created_at")
        .bind(p.universe.0)
        .bind(p.player.0)
        .bind(p.account.0)
        .bind(Uuid::new_v4())
        .bind(name)
        .bind(digest)
        .bind(MAX_PLAYER_KEYS)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?
        .ok_or(StoreError::Conflict)?;
    let key = metadata(row)?;
    tx.commit().await.map_err(db_error)?;
    Ok(key)
}

pub(super) async fn list_player_keys(
    store: &PgStore,
    p: Principal,
) -> Result<Vec<PlayerApiKey>, StoreError> {
    sqlx::query(
        "SELECT id,name,created_at FROM player_api_keys
         WHERE universe=$1 AND player=$2 AND account=$3 ORDER BY created_at DESC,id",
    )
    .bind(p.universe.0)
    .bind(p.player.0)
    .bind(p.account.0)
    .fetch_all(store.read_pool()?)
    .await
    .map_err(db_error)?
    .into_iter()
    .map(metadata)
    .collect()
}

pub(super) async fn rename_player_key(
    store: &PgStore,
    p: Principal,
    id: Uuid,
    name: &str,
) -> Result<PlayerApiKey, StoreError> {
    let row = sqlx::query(
        "UPDATE player_api_keys SET name=$5
         WHERE universe=$1 AND player=$2 AND account=$3 AND id=$4 RETURNING id,name,created_at",
    )
    .bind(p.universe.0)
    .bind(p.player.0)
    .bind(p.account.0)
    .bind(id)
    .bind(name)
    .fetch_optional(store.admission_pool()?)
    .await
    .map_err(db_error)?
    .ok_or(StoreError::NotFound)?;
    metadata(row)
}

pub(super) async fn revoke_player_key(
    store: &PgStore,
    p: Principal,
    id: Uuid,
) -> Result<(), StoreError> {
    sqlx::query(
        "DELETE FROM player_api_keys
         WHERE universe=$1 AND player=$2 AND account=$3 AND id=$4 RETURNING id",
    )
    .bind(p.universe.0)
    .bind(p.player.0)
    .bind(p.account.0)
    .bind(id)
    .fetch_optional(store.admission_pool()?)
    .await
    .map_err(db_error)?
    .ok_or(StoreError::NotFound)?;
    Ok(())
}

pub(super) async fn authenticate_player_key(
    store: &PgStore,
    digest: &str,
) -> Result<Option<AuthenticatedPlayerKey>, StoreError> {
    let row = sqlx::query("SELECT k.account,k.player,k.universe,k.permissions,u.name,COALESCE(p.player_access,'{}'::jsonb) AS player_access
        FROM player_api_keys k JOIN universe_memberships m USING(universe,player,account)
        JOIN universes u ON u.id=k.universe LEFT JOIN universe_policies_v2 p ON p.universe=k.universe WHERE k.digest=$1")
        .bind(digest)
        .fetch_optional(store.read_pool()?)
        .await
        .map_err(db_error)?;
    row.map(|r| {
        let session = AuthenticatedSession {
            account: AccountId(r.try_get("account").map_err(db_error)?),
            csrf: String::new(),
            expires_at: i64::MAX,
            memberships: vec![Membership {
                player: PlayerId(r.try_get("player").map_err(db_error)?),
                universe: UniverseId(r.try_get("universe").map_err(db_error)?),
                universe_name: r.try_get("name").map_err(db_error)?,
                player_access: Some(
                    r.try_get::<sqlx::types::Json<player_permissions::PlayerAccessPolicy>, _>(
                        "player_access",
                    )
                    .map_err(db_error)?
                    .0,
                ),
            }],
        };
        let grant = r
            .try_get::<sqlx::types::Json<player_permissions::PermissionRules>, _>("permissions")
            .map_err(db_error)?
            .0;
        Ok(AuthenticatedPlayerKey { session, grant })
    })
    .transpose()
}
