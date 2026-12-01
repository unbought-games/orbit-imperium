use super::*;
use axum::{
    extract::{Form, Query},
    response::Redirect,
};
use unbought_auth::{Error, LoginStore, LoginTransaction};
pub(super) fn session_error(error: StoreError) -> ServiceError {
    match error {
        StoreError::Conflict | StoreError::NotFound => ServiceError::Unauthenticated,
        other => other.into(),
    }
}
fn provider_error(error: Error) -> ServiceError {
    match error {
        Error::Unavailable => ServiceError::Unavailable,
        _ => ServiceError::Unauthenticated,
    }
}
struct Transactions<'a, S>(&'a S);
impl<S: IdentityStore> LoginStore for Transactions<'_, S> {
    async fn insert(&self, t: LoginTransaction) -> unbought_auth::Result<()> {
        self.0
            .save_oidc_login(t)
            .await
            .map_err(|_| Error::Unavailable)
    }
    async fn consume(
        &self,
        issuer: &str,
        client: &str,
        state: &str,
        browser: &str,
        now: i64,
    ) -> unbought_auth::Result<Option<LoginTransaction>> {
        self.0
            .consume_oidc_login(issuer, client, state, browser, now)
            .await
            .map_err(|_| Error::Unavailable)
    }
}
fn browser(h: &HeaderMap) -> Option<&str> {
    h.get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|v| v.trim().strip_prefix("orbit_oidc="))
}
#[derive(Deserialize)]
pub(super) struct LoginQuery {
    #[serde(default)]
    return_to: Option<String>,
    #[serde(default)]
    verify: bool,
    #[serde(default)]
    signup: bool,
}
pub(super) async fn configuration<S: IdentityStore + GameStore>(
    State(s): State<Arc<HttpState<S>>>,
) -> Result<Response, Problem> {
    let universes = if s.oidc.is_some() || s.config.signup.is_some() {
        s.updates
            .universe_summaries()
            .await
            .map_err(ServiceError::from)?
    } else {
        vec![]
    };
    let universes: Vec<_> = universes
        .into_iter()
        .filter(|universe| {
            s.oidc.is_some()
                || s.config
                    .signup
                    .is_some_and(|binding| binding.universe == universe.universe)
        })
        .collect();
    let mut config = serde_json::json!({
        "mode": if s.oidc.is_some() { "oidc" } else { "local" },
        "universes": universes,
        "client_id": s.oidc.as_ref().map(|r| r.configuration().client_id.as_str()),
        "hosted_universe": hosted_auth::universe(&s).map(|id| id.0),
        "account_url": s.config.account_url,
        "accounts_url": s.oidc.as_ref().map(|r| r.configuration().issuer.trim_end_matches("/api/auth"))
    });
    if s.updates.newspaper_enabled() {
        config["newspaper"] = true.into();
    }
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(config)).into_response())
}
#[derive(Default, Deserialize)]
pub(super) struct EntryQuery {
    #[serde(default)]
    signup: bool,
}

pub(super) async fn entry<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Query(q): Query<EntryQuery>,
) -> Result<Response, Problem> {
    if !hosted_auth::enabled(&s) {
        return Ok((
            [(header::CACHE_CONTROL, "no-store")],
            Redirect::to(if q.signup { "/signup" } else { "/login" }),
        )
            .into_response());
    }
    let return_to = hosted_auth::return_path(hosted_auth::universe(&s));
    login(
        State(s),
        h,
        Query(LoginQuery {
            return_to: Some(return_to),
            verify: false,
            signup: q.signup,
        }),
    )
    .await
}

pub(super) async fn login<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Query(q): Query<LoginQuery>,
) -> Result<Response, Problem> {
    if q.return_to
        .as_deref()
        .is_some_and(|p| p.starts_with(native_auth::RETURN_PREFIX))
    {
        return Err(ServiceError::Malformed.into());
    }
    begin(&s, &h, q).await
}

pub(super) async fn begin_native<S: IdentityStore>(
    s: &HttpState<S>,
    h: &HeaderMap,
    path: String,
) -> Result<Response, Problem> {
    begin(
        s,
        h,
        LoginQuery {
            return_to: Some(path),
            signup: false,
            verify: false,
        },
    )
    .await
}

async fn begin<S: IdentityStore>(
    s: &HttpState<S>,
    h: &HeaderMap,
    q: LoginQuery,
) -> Result<Response, Problem> {
    let rp = s.oidc.as_ref().ok_or(ServiceError::Forbidden)?;
    let secret = browser(h)
        .map(str::to_owned)
        .unwrap_or_else(unbought_auth::random_secret);
    // Verification email returns may arrive without an Orbit session. Start
    // ordinary authentication then; a supplied session must still revalidate
    // and bind the transaction to its existing subject (never downgrade errors).
    let expected = if let (true, Some(token)) = (q.verify, token(h)) {
        Some(
            s.updates
                .revalidate_oidc(&token_digest(token), rp)
                .await
                .map_err(session_error)?
                .subject,
        )
    } else {
        None
    };
    let url = rp
        .begin(
            &Transactions(&s.updates),
            &secret,
            q.return_to.as_deref().unwrap_or("/"),
            expected,
        )
        .await
        .map_err(provider_error)?;
    let invite_entry = q
        .return_to
        .as_deref()
        .is_some_and(hosted_auth::invitation_return);
    let url = hosted_auth::authorization_url(
        url,
        hosted_auth::enabled(s) || invite_entry,
        q.signup && !q.verify,
    );
    let url = if invite_entry {
        hosted_auth::invitation_authorization_url(url, q.return_to.as_deref().unwrap())?
    } else {
        url
    };
    let cookie = s.config.session_cookie("orbit_oidc", &secret, 600);
    Ok((
        [
            (header::SET_COOKIE, cookie),
            (header::CACHE_CONTROL, "no-store".into()),
        ],
        Redirect::to(&url),
    )
        .into_response())
}
#[derive(Deserialize)]
pub(super) struct Callback {
    code: String,
    state: String,
    iss: String,
}
pub(super) async fn callback<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Query(q): Query<Callback>,
    attribution: Option<Extension<orbit_application::ServerAttribution>>,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Response, Problem> {
    let rp = s.oidc.as_ref().ok_or(ServiceError::Forbidden)?;
    let (tokens, path) = rp
        .callback(
            &Transactions(&s.updates),
            browser(&h).ok_or(ServiceError::Unauthenticated)?,
            &q.state,
            &q.code,
            &q.iss,
        )
        .await
        .map_err(provider_error)?;
    if let Some(profiles) = &s.profiles {
        profiles.signed_in(&tokens.identity);
    }
    if path.starts_with(native_auth::RETURN_PREFIX) {
        return native_auth::finish(&s, tokens, &path, attribution.map(|Extension(v)| v.0)).await;
    }
    // Orbit's cookie parser intentionally retains its existing 64-hex-character format.
    let secret = unbought_auth::digest(&unbought_auth::random_secret());
    let csrf = unbought_auth::random_secret();
    let session = s
        .updates
        .complete_oidc_login_attributed(
            tokens,
            &token_digest(&secret),
            &csrf,
            token(&h).map(token_digest),
            attribution.as_ref().map(|Extension(value)| value.0.clone()),
        )
        .await
        .map_err(ServiceError::from)?;
    let source = login_source(peer.map(|Extension(ConnectInfo(address))| address));
    let analytics_account = session.account;
    let path = hosted_auth::finish_entry(path, hosted_auth::universe(&s), |universe| {
        oidc_enrollment::enroll(
            &s,
            session,
            universe,
            source,
            None,
            None,
            attribution.map(|Extension(value)| value.0),
        )
    })
    .await;
    let mut response = (
        [
            (
                header::SET_COOKIE,
                cookie(&s, &secret, SESSION_IDLE_SECONDS),
            ),
            (header::CACHE_CONTROL, "no-store".into()),
        ],
        Redirect::to(&path),
    )
        .into_response();
    response
        .extensions_mut()
        .insert(orbit_application::ServerAnalyticsIdentity(
            analytics_account,
        ));
    Ok(response)
}
pub(super) async fn identity<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
) -> Result<Response, Problem> {
    let rp = s.oidc.as_ref().ok_or(ServiceError::Forbidden)?;
    let digest = native_auth::player_digest(&s, &h)
        .await?
        .ok_or(ServiceError::Unauthenticated)?;
    let identity = s
        .updates
        .revalidate_oidc(&digest, rp)
        .await
        .map_err(session_error)?;
    let display = display_identity(&identity, &rp.configuration().issuer, unbought_auth::now());
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(display)).into_response())
}

#[derive(serde::Serialize)]
struct DisplayIdentity<'a> {
    username: &'a str,
    email_verified: bool,
    expires_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    supporter_tier: Option<u8>,
}

fn display_identity<'a>(
    identity: &'a unbought_auth::Identity,
    issuer: &str,
    now: i64,
) -> DisplayIdentity<'a> {
    // Other OIDC providers may authenticate players, but cannot assert an
    // Unbought membership. Never copy this display snapshot into game state.
    let trusted = issuer == "https://accounts.unbought.games/api/auth"
        && identity.issuer == issuer
        && identity.expires_at > now;
    DisplayIdentity {
        username: &identity.username,
        email_verified: identity.email_verified,
        expires_at: identity.expires_at,
        supporter_tier: identity
            .supporter_tier
            .filter(|tier| trusted && (1..=3).contains(tier)),
    }
}

#[cfg(test)]
mod display_tests {
    use super::*;

    #[test]
    fn supporter_display_requires_a_current_trusted_recognized_claim() {
        let issuer = "https://accounts.unbought.games/api/auth";
        let mut identity = unbought_auth::Identity {
            issuer: issuer.into(),
            subject: "subject".into(),
            username: "player".into(),
            email_verified: false,
            supporter_tier: None,
            session_id: "sid".into(),
            issued_at: 100,
            expires_at: 400,
        };
        for tier in [None, Some(0), Some(1), Some(2), Some(3), Some(4)] {
            identity.supporter_tier = tier;
            let display = serde_json::to_value(display_identity(&identity, issuer, 200)).unwrap();
            assert_eq!(
                display["supporter_tier"].as_u64(),
                tier.filter(|t| (1..=3).contains(t)).map(u64::from)
            );
            assert_eq!(display["username"], "player");
            assert!(display.get("subject").is_none());
            assert!(display.get("session_id").is_none());
        }
        identity.supporter_tier = Some(3);
        assert_eq!(
            display_identity(&identity, issuer, 400).supporter_tier,
            None
        );
        assert_eq!(
            display_identity(&identity, "https://other.test", 200).supporter_tier,
            None
        );
        identity.issuer = "https://other.test".into();
        assert_eq!(
            display_identity(&identity, &identity.issuer, 200).supporter_tier,
            None
        );
        assert_eq!(
            display_identity(&identity, issuer, 200).supporter_tier,
            None
        );
    }
}
#[derive(Deserialize)]
pub(super) struct Enrollment {
    #[serde(default)]
    invitation_code: Option<String>,
    #[serde(default)]
    recruitment: Option<RecruitmentIntent>,
    universe: uuid::Uuid,
}
pub(super) async fn enroll<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    attribution: Option<Extension<orbit_application::ServerAttribution>>,
    ApiJson(body): ApiJson<Enrollment>,
) -> Result<Response, Problem> {
    // Local accounts can rejoin their configured universe after empire removal.
    // Shared Accounts logins retain the existing multi-universe enrollment path.
    if s.oidc.is_none()
        && s.config
            .signup
            .is_none_or(|policy| policy.universe.0 != body.universe)
    {
        return Err(ServiceError::Forbidden.into());
    }
    let session = authenticate(&s, &h, true).await?;
    let expected_epoch = if let Some(code) = &body.invitation_code {
        if code.len() > 200 {
            return Err(ServiceError::Forbidden.into());
        }
        let issuer = &s
            .oidc
            .as_ref()
            .ok_or(ServiceError::Forbidden)?
            .configuration()
            .issuer;
        let binding = s
            .updates
            .game_invitation_destination(code, issuer)
            .await
            .map_err(ServiceError::from)?
            .ok_or(ServiceError::NotFound)?;
        if binding.universe_id != body.universe {
            return Err(ServiceError::Forbidden.into());
        }
        Some(Epoch(binding.epoch_id))
    } else {
        None
    };
    let source = login_source(peer.map(|Extension(ConnectInfo(address))| address));
    let analytics_account = session.account;
    let mut response = oidc_enrollment::enroll(
        &s,
        session,
        UniverseId(body.universe),
        source,
        body.recruitment,
        expected_epoch,
        attribution.map(|Extension(value)| value.0),
    )
    .await?;
    response
        .extensions_mut()
        .insert(orbit_application::ServerAnalyticsIdentity(
            analytics_account,
        ));
    Ok(response)
}

#[derive(Deserialize)]
pub(super) struct LogoutForm {
    logout_token: String,
}
pub(super) async fn logout<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    Form(body): Form<LogoutForm>,
) -> Result<Response, Problem> {
    let rp = s.oidc.as_ref().ok_or(ServiceError::Forbidden)?;
    let event = rp
        .logout(&body.logout_token)
        .await
        .map_err(provider_error)?;
    s.updates
        .revoke_oidc(
            &rp.configuration().issuer,
            &rp.configuration().client_id,
            event,
        )
        .await
        .map_err(ServiceError::from)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct JourneyLogin {
    return_to: Option<String>,
    #[serde(default)]
    verify: bool,
    handoff: String,
    #[serde(default)]
    entry: bool,
    #[serde(default)]
    signup: bool,
}
pub(super) async fn login_journey<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    ApiJson(body): ApiJson<JourneyLogin>,
) -> Result<Response, Problem> {
    origin(&s, &h)?;
    if body.handoff.len() < 16
        || body.handoff.len() > 128
        || !body
            .handoff
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._~-".contains(&c))
    {
        return Err(ServiceError::Forbidden.into());
    }
    let response = if body.entry {
        entry(
            State(s),
            h,
            Query(EntryQuery {
                signup: body.signup,
            }),
        )
        .await?
    } else {
        login(
            State(s),
            h,
            Query(LoginQuery {
                return_to: body.return_to,
                verify: body.verify,
                signup: body.signup,
            }),
        )
        .await?
    };
    let mut headers = response.headers().clone();
    let url = headers
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .ok_or(ServiceError::Unavailable)?
        .to_owned();
    headers.remove(header::LOCATION);
    Ok((
        headers,
        Json(serde_json::json!({"url":format!("{url}#analytics_handoff={}",body.handoff)})),
    )
        .into_response())
}
