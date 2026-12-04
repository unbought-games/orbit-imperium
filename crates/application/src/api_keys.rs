//! Player-issued bearer keys always carry the read-only grant in this release.
use crate::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const PLAYER_KEY_PREFIX: &str = "orbit_key_";
pub const MAX_PLAYER_KEYS: i64 = 20;

#[derive(Serialize)]
pub struct PlayerApiKey {
    pub id: Uuid,
    pub name: String,
    pub created_at: i64,
}

pub struct AuthenticatedPlayerKey {
    pub session: AuthenticatedSession,
    pub grant: player_permissions::PermissionRules,
}

#[derive(Serialize)]
pub struct IssuedPlayerKey {
    pub key: PlayerApiKey,
    pub secret: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerKeyName {
    pub name: String,
}
impl PlayerKeyName {
    pub fn validated(&self) -> Result<&str, ServiceError> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 80 || self.name.chars().any(char::is_control) {
            return Err(ServiceError::Malformed);
        }
        Ok(name)
    }
}

pub async fn issue_player_key<S: IdentityStore>(
    store: &S,
    owner: Principal,
    name: &str,
) -> Result<IssuedPlayerKey, ServiceError> {
    let secret = format!("{PLAYER_KEY_PREFIX}{}", unbought_auth::random_secret());
    let key = store
        .create_player_key(owner, name, &token_digest(&secret))
        .await?;
    Ok(IssuedPlayerKey { key, secret })
}
