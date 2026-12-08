use crate::*;
use serde::Serialize;
use uuid::Uuid;

#[derive(Clone, Debug, Serialize)]
pub struct Bootstrap {
    pub version: u8,
    pub signup_enabled: bool,
    pub result: BootstrapResult,
}
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum BootstrapResult {
    Anonymous,
    Unavailable {
        code: BootstrapError,
    },
    Authenticated {
        session: AuthenticatedSession,
        #[serde(skip_serializing_if = "Option::is_none")]
        authentication: Option<OidcSessionMetadata>,
        game: BootstrapGame,
    },
}
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum BootstrapGame {
    Ready { snapshot: Box<InitialGameSnapshot> },
    NoMembership,
    Unavailable { code: BootstrapError },
}
#[derive(Clone, Copy, Debug, Serialize)]
pub enum BootstrapError {
    Unavailable,
    MembershipUnavailable,
    UnsupportedProtocol,
}
#[derive(Clone, Debug, Serialize)]
pub struct InitialGameSnapshot {
    pub request_id: Uuid,
    pub candidate: BindingCandidate,
    pub view: InitialGameView,
    pub settings: BoundSettings,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tutorial: Option<TutorialView>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum InitialGameView {
    V2(Box<ReadSnapshot<BoundView>>),
    V3(Box<ReadSnapshot<BoundView3>>),
    V4(Box<ReadSnapshot<BoundView4>>),
}
impl InitialGameView {
    fn identity(&self) -> (i32, Binding, Uuid, &Hash, i32) {
        match self {
            Self::V2(v) => (
                v.protocol,
                v.binding,
                v.request_id,
                &v.view.profile_hash,
                v.view.speed,
            ),
            Self::V3(v) => (
                v.protocol,
                v.binding,
                v.request_id,
                &v.profile_hash,
                v.speed,
            ),
            Self::V4(v) => {
                let v = &v.progression;
                (
                    v.protocol,
                    v.binding,
                    v.request_id,
                    &v.profile_hash,
                    v.speed,
                )
            }
        }
    }
}
impl<S: GameStore> GameService<S> {
    pub async fn initial_game(
        &self,
        session: &AuthenticatedSession,
        request_id: Uuid,
    ) -> Result<Option<InitialGameSnapshot>, ServiceError> {
        self.initial_game_for(session, request_id, None).await
    }
    pub async fn initial_game_for(
        &self,
        session: &AuthenticatedSession,
        request_id: Uuid,
        target: Option<&str>,
    ) -> Result<Option<InitialGameSnapshot>, ServiceError> {
        let membership = if let Some(target) = target {
            Some(
                session
                    .memberships
                    .iter()
                    .find(|m| m.matches_universe(target))
                    .ok_or(ServiceError::Forbidden)?,
            )
        } else {
            session.memberships.first()
        };
        let Some(membership) = membership else {
            return Ok(None);
        };
        use player_permissions::{CredentialKind, routes};
        let p = Principal {
            account: session.account,
            player: membership.player,
            universe: membership.universe,
        };
        let loaded;
        let policy = match &membership.player_access {
            Some(policy) => policy,
            None => {
                loaded = self.store.bootstrap_player_policy(p).await?;
                &loaded
            }
        };
        for access in [
            routes::EMPIRE_BINDING,
            routes::EMPIRE_OVERVIEW,
            routes::UNIVERSE_SETTINGS,
        ] {
            policy.authorize(&CredentialKind::Player, access)?;
        }
        for _ in 0..3 {
            match self.initial_game_attempt(p, request_id, policy).await {
                Err(ServiceError::EpochChanged) => continue,
                other => return other.map(Some),
            }
        }
        Err(ServiceError::EpochChanged)
    }
    async fn initial_game_attempt(
        &self,
        p: Principal,
        request_id: Uuid,
        policy: &player_permissions::PlayerAccessPolicy,
    ) -> Result<InitialGameSnapshot, ServiceError> {
        let (b, sampled_at) = self.store.current_binding(p.account, p.universe).await?;
        if b.account != p.account || b.player != p.player || b.universe != p.universe {
            return Err(ServiceError::InvariantFailure);
        }
        let c = QueryContext {
            binding: b,
            request_id,
        };
        let facts = self.read_viewer_snapshot(p, b).await?;
        let candidate = BindingCandidate {
            binding: b,
            request_id,
            sampled_at,
            protocol: facts.rules.protocol(),
        };
        let settings = BoundSettings::from_rules(&facts.rules, &c);
        let (view, tutorial) = match candidate.protocol {
            2 => {
                let mut read = facts.try_map(|facts| Self::project_bound_view(facts, c))?;
                read.facts.view.sampled_at = read.progress.sampled_at;
                (InitialGameView::V2(Box::new(read)), None)
            }
            3 => {
                let mut read =
                    facts.try_map(|facts| crate::progression::progression_projection(&facts, c))?;
                read.facts.sampled_at = read.progress.sampled_at;
                (InitialGameView::V3(Box::new(read)), None)
            }
            4 => {
                let tutorial = match policy.authorize(
                    &player_permissions::CredentialKind::Player,
                    player_permissions::world_query::classify(&WorldQueryKind::Tutorial),
                ) {
                    Ok(()) => Some(tutorial_view(
                        facts.world.as_ref().ok_or(ServiceError::InvariantFailure)?,
                        &facts.rules,
                        p.player,
                        facts.at,
                    )?),
                    Err(ServiceError::Forbidden) => None,
                    Err(error) => return Err(error),
                };
                let mut read = self.project_world_snapshot(p, c, facts).await?;
                read.facts.progression.sampled_at = read.progress.sampled_at;
                (InitialGameView::V4(Box::new(read)), tutorial)
            }
            _ => return Err(ServiceError::UnsupportedProtocol),
        };
        let (protocol, binding, id, profile, speed) = view.identity();
        if protocol != candidate.protocol
            || binding != b
            || id != request_id
            || settings.protocol != protocol
            || settings.binding != b
            || settings.request_id != request_id
            || &settings.profile_hash != profile
            || settings.speed != speed
        {
            return Err(ServiceError::InvariantFailure);
        }
        Ok(InitialGameSnapshot {
            request_id,
            candidate,
            view,
            settings,
            tutorial,
        })
    }
}

/// Matches the public universe URL key in the browser and PostgreSQL.
pub fn universe_route_key(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            ' ' => "-".into(),
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' => c.to_ascii_lowercase().to_string(),
            _ => format!("~{:x}~", u32::from(c)),
        })
        .collect()
}

/// Nonsecret evidence for an authenticated caller's own identity lifetime.
#[derive(Clone, Debug, Serialize)]
pub struct OidcSessionMetadata {
    /// Unix seconds; verified identity expiry, not the Orbit cookie idle deadline.
    pub identity_valid_until: i64,
    /// Random generation changed only by a durably committed rotation or login.
    pub refresh_generation: String,
}

#[cfg(test)]
mod route_key_tests {
    use super::*;
    #[test]
    fn public_universe_keys_match_ascii_and_escaped_unicode_routes() {
        for (name, key) in [
            ("Orion Reach", "orion-reach"),
            ("A/B", "a~2f~b"),
            ("世界", "~4e16~~754c~"),
            ("..", "~2e~~2e~"),
        ] {
            assert_eq!(universe_route_key(name), key);
        }
    }
}
