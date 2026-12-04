use super::*;
use permissions::{Access, CredentialKind, PlayerAccessPolicy};

pub(super) struct VerifiedSession {
    pub session: AuthenticatedSession,
    pub kind: CredentialKind,
}

impl VerifiedSession {
    pub fn into_player_session(self) -> Result<AuthenticatedSession, Problem> {
        match self.kind {
            CredentialKind::Player => Ok(self.session),
            _ => Err(ServiceError::Forbidden.into()),
        }
    }

    pub fn policy(&self, u: UniverseId) -> Result<&PlayerAccessPolicy, Problem> {
        Ok(self
            .session
            .memberships
            .iter()
            .find(|m| m.universe == u)
            .ok_or(ServiceError::NotFound)?
            .player_access
            .as_ref()
            .ok_or(ServiceError::Unavailable)?)
    }

    pub fn require(&self, u: UniverseId, access: Access) -> Result<(), Problem> {
        Ok(self.policy(u)?.authorize(&self.kind, access)?)
    }

    pub fn authorize(self, u: UniverseId, access: Access) -> Result<AuthenticatedSession, Problem> {
        self.require(u, access)?;
        Ok(self.session)
    }

    // No client-selected universe can relax policy on a universe-less asset route.
    pub fn require_global(&self, access: Access) -> Result<(), Problem> {
        let memberships = &self.session.memberships;
        if !matches!(self.kind, CredentialKind::Player) && memberships.len() != 1 {
            return Err(ServiceError::Forbidden.into());
        }
        if memberships.is_empty() {
            PlayerAccessPolicy::default().authorize(&self.kind, access)?;
        }
        for m in memberships {
            m.player_access
                .as_ref()
                .ok_or(ServiceError::Unavailable)?
                .authorize(&self.kind, access)?;
        }
        Ok(())
    }
}

pub(super) async fn authenticate_gameplay<S: IdentityStore>(
    s: &HttpState<S>,
    h: &HeaderMap,
    mutation: bool,
) -> Result<VerifiedSession, Problem> {
    verify_credential(s, h, mutation, SessionRead::Gameplay).await
}

pub(super) async fn verify_credential<S: IdentityStore>(
    s: &HttpState<S>,
    h: &HeaderMap,
    mutation: bool,
    purpose: SessionRead,
) -> Result<VerifiedSession, Problem> {
    let _timing = request_observation::AuthenticationTimer::new();
    if let Some(value) = h.get(header::AUTHORIZATION) {
        if native_auth::bearer(h).is_some() {
            return Ok(VerifiedSession {
                session: native_auth::authenticate(s, h, purpose).await?,
                kind: CredentialKind::Player,
            });
        }
        let bearer = value
            .to_str()
            .ok()
            .and_then(|v| v.strip_prefix("Bearer "))
            .filter(|v| !v.is_empty() && v.len() <= 256)
            .ok_or(ServiceError::Unauthenticated)?;
        if bearer.starts_with(PLAYER_KEY_PREFIX) {
            let key = s
                .updates
                .authenticate_player_key(&token_digest(bearer))
                .await
                .map_err(ServiceError::from)?
                .ok_or(ServiceError::Unauthenticated)?;
            return Ok(VerifiedSession {
                session: key.session,
                kind: CredentialKind::Delegated(key.grant),
            });
        }
        let session = s
            .updates
            .authenticate_machine(&token_digest(bearer))
            .await
            .map_err(ServiceError::from)?
            .ok_or(ServiceError::Unauthenticated)?;
        return Ok(VerifiedSession {
            session,
            kind: CredentialKind::Machine,
        });
    }
    if let Some(rp) = &s.oidc {
        s.updates
            .revalidate_oidc(
                &token_digest(token(h).ok_or(ServiceError::Unauthenticated)?),
                rp,
            )
            .await
            .map_err(oidc::session_error)?;
    }
    let session = s
        .sessions
        .authenticate_for(token(h).ok_or(ServiceError::Unauthenticated)?, purpose)
        .await?;
    if mutation {
        origin(s, h)?;
        if h.get("x-csrf-token").and_then(|v| v.to_str().ok()) != Some(session.csrf.as_str()) {
            return Err(ServiceError::Forbidden.into());
        }
    }
    Ok(VerifiedSession {
        session,
        kind: CredentialKind::Player,
    })
}
