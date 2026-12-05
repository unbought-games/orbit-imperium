//! The confidential OIDC client remains on Orbit. Only a one-use PKCE code
//! crosses the system browser boundary, always to the same app callback.
use super::*;
use axum::{extract::Query, response::Redirect};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest as _, Sha256};

const BEARER_PREFIX: &str = "orbit_native_";
pub(super) const RETURN_PREFIX: &str = "/_native_handoff/";

pub(super) fn router<S: IdentityStore + 'static>() -> Router<Arc<HttpState<S>>> {
    Router::new()
        .route("/v1/auth/native/login", get(login::<S>))
        .route("/v1/auth/native/exchange", post(exchange::<S>))
        .route("/v1/auth/native/logout", post(logout_device::<S>))
        .route("/v1/auth/native/logout-all", post(logout_all::<S>))
}

fn unreserved(value: &str) -> bool {
    value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    state: String,
    code_challenge: String,
    code_challenge_method: String,
}

impl Start {
    fn return_path(&self) -> Result<String, ServiceError> {
        if self.code_challenge_method != "S256"
            || !(16..=128).contains(&self.state.len())
            || !unreserved(&self.state)
            || self.code_challenge.len() != 43
            || !URL_SAFE_NO_PAD
                .decode(&self.code_challenge)
                .is_ok_and(|bytes| bytes.len() == 32)
        {
            return Err(ServiceError::Malformed);
        }
        Ok(format!(
            "{RETURN_PREFIX}{}/{}",
            self.state, self.code_challenge
        ))
    }
}

async fn login<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    query: Result<Query<Start>, axum::extract::rejection::QueryRejection>,
) -> Result<Response, Problem> {
    let Query(start) = query.map_err(|_| ServiceError::Malformed)?;
    oidc::begin_native(&s, &h, start.return_path()?).await
}

pub(super) async fn finish<S: IdentityStore>(
    s: &HttpState<S>,
    tokens: unbought_auth::Tokens,
    path: &str,
    attribution: Option<serde_json::Value>,
) -> Result<Response, Problem> {
    // Only the native entry point can store this reserved transaction path.
    let (state, challenge) = path
        .strip_prefix(RETURN_PREFIX)
        .and_then(|path| path.split_once('/'))
        .ok_or(ServiceError::Malformed)?;
    let code = unbought_auth::random_secret();
    let session = s
        .updates
        .complete_native_login(
            tokens,
            NativeHandoff {
                code_digest: &token_digest(&code),
                challenge,
            },
            attribution,
        )
        .await
        .map_err(ServiceError::from)?;
    let mut response = (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
        ],
        Redirect::to(&format!(
            "orbitimperium://auth/callback?code={code}&state={state}"
        )),
    )
        .into_response();
    response
        .extensions_mut()
        .insert(ServerAnalyticsIdentity(session.account));
    Ok(response)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Exchange {
    code: String,
    code_verifier: String,
}
fn pkce_challenge(verifier: &str) -> Result<String, ServiceError> {
    if !(43..=128).contains(&verifier.len()) || !unreserved(verifier) {
        return Err(ServiceError::Malformed);
    }
    Ok(URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())))
}

async fn exchange<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    ApiJson(q): ApiJson<Exchange>,
) -> Result<Response, Problem> {
    s.oidc.as_ref().ok_or(ServiceError::Forbidden)?;
    if q.code.is_empty() || q.code.len() > 128 || !unreserved(&q.code) {
        return Err(ServiceError::Malformed.into());
    }
    let challenge = pkce_challenge(&q.code_verifier)?;
    let bearer = format!("{BEARER_PREFIX}{}", unbought_auth::random_secret());
    s.updates
        .exchange_native_code(&token_digest(&q.code), &challenge, &token_digest(&bearer))
        .await
        .map_err(oidc::session_error)?;
    Ok(bound_api::no_store_json(
        serde_json::json!({"access_token":bearer,"token_type":"Bearer"}),
    ))
}

pub(super) fn bearer(h: &HeaderMap) -> Option<&str> {
    h.get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .filter(|v| v.starts_with(BEARER_PREFIX) && v.len() <= 256)
}

async fn digest<S: IdentityStore>(s: &HttpState<S>, h: &HeaderMap) -> Result<String, Problem> {
    let bearer = bearer(h).ok_or(ServiceError::Unauthenticated)?;
    s.updates
        .native_session_digest(&token_digest(bearer))
        .await
        .map_err(oidc::session_error)
        .map_err(Into::into)
}

/// Resolve a player credential for integrations that also verify the OIDC identity.
/// An explicit Authorization header always takes precedence over browser cookies.
pub async fn resolve_player_session_digest<S: IdentityStore>(
    store: &S,
    h: &HeaderMap,
) -> Result<Option<String>, StoreError> {
    if let Some(bearer) = bearer(h) {
        return store
            .native_session_digest(&token_digest(bearer))
            .await
            .map(Some);
    }
    Ok(if h.contains_key(header::AUTHORIZATION) {
        None
    } else {
        token(h).map(token_digest)
    })
}

pub(super) async fn player_digest<S: IdentityStore>(
    s: &HttpState<S>,
    h: &HeaderMap,
) -> Result<Option<String>, Problem> {
    resolve_player_session_digest(&s.updates, h)
        .await
        .map_err(oidc::session_error)
        .map_err(Into::into)
}

pub(super) async fn authenticate<S: IdentityStore>(
    s: &HttpState<S>,
    h: &HeaderMap,
    purpose: SessionRead,
) -> Result<AuthenticatedSession, Problem> {
    let rp = s.oidc.as_ref().ok_or(ServiceError::Unauthenticated)?;
    let digest = digest(s, h).await?;
    s.updates
        .revalidate_oidc(&digest, rp)
        .await
        .map_err(oidc::session_error)?;
    s.updates
        .lookup_session_for(&digest, purpose)
        .await
        .map_err(ServiceError::from)?
        .ok_or(ServiceError::Unauthenticated.into())
}

pub(super) async fn renew<S: IdentityStore>(
    s: &HttpState<S>,
    h: &HeaderMap,
) -> Result<Response, Problem> {
    let rp = s.oidc.as_ref().ok_or(ServiceError::Unauthenticated)?;
    s.updates
        .renew_session(&digest(s, h).await?, Some(rp))
        .await
        .map_err(oidc::session_error)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn logout_device<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
) -> Result<StatusCode, Problem> {
    s.updates
        .revoke_session(&digest(&s, &h).await?)
        .await
        .map_err(ServiceError::from)?;
    Ok(StatusCode::NO_CONTENT)
}

async fn logout_all<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
) -> Result<StatusCode, Problem> {
    let session = authenticate(&s, &h, SessionRead::Identity).await?;
    s.updates
        .revoke_native_devices(session.account)
        .await
        .map_err(ServiceError::from)?;
    Ok(StatusCode::NO_CONTENT)
}
