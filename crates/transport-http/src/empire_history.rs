use super::*;
use axum::extract::Query;
use permissions::{Access, CredentialKind};
use player_access::VerifiedSession;

// Archived empires can outlive membership. Resolve the resource before attaching
// an account identity so a delegated credential cannot expose another empire.
async fn archive_account<S: IdentityStore>(
    s: &HttpState<S>,
    viewer: Option<&VerifiedSession>,
    resource: ArchiveResource,
    access: Access,
) -> Result<Option<AccountId>, Problem> {
    let Some(v) = viewer else { return Ok(None) };
    let scope = s
        .updates
        .archive_scope(resource)
        .await
        .map_err(ServiceError::from)?;
    if !matches!(v.kind, CredentialKind::Player)
        && !v
            .session
            .memberships
            .iter()
            .any(|m| m.universe == scope.universe && m.player == scope.player)
    {
        return match access {
            Access::PublicOrPlayer(_) => Ok(None),
            _ => Err(ServiceError::NotFound.into()),
        };
    }
    match scope.policy.authorize(&v.kind, access) {
        Ok(()) => Ok(Some(v.session.account)),
        Err(ServiceError::Forbidden) if matches!(access, Access::PublicOrPlayer(_)) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

async fn viewer<S: IdentityStore>(
    s: &HttpState<S>,
    h: &HeaderMap,
) -> Result<Option<VerifiedSession>, Problem> {
    if token(h).is_some() || h.contains_key(header::AUTHORIZATION) {
        match authenticate_gameplay(s, h, false).await {
            Ok(session) => Ok(Some(session)),
            // Public archives remain public after a browser session expires.
            // Invalid explicit machine credentials must never become anonymous.
            Err(Problem(ServiceError::Unauthenticated))
                if !h.contains_key(header::AUTHORIZATION) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    } else {
        Ok(None)
    }
}
async fn budget<S: GameStore + IdentityStore>(
    s: &HttpState<S>,
    h: &HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Option<Response>, Problem> {
    super::bots::public_access(s, h, None).await?;
    let source = login_source(peer.map(|Extension(ConnectInfo(a))| a));
    Ok(s.alliance_public_budget
        .lock()
        .await
        .admit(source, &source.to_string(), 120, Instant::now())
        .err()
        .map(rate_limited))
}
pub(super) async fn profile<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path(player): Path<uuid::Uuid>,
    Query(q): Query<HistoryQuery>,
) -> Result<Response, Problem> {
    if let Some(r) = budget(&s, &h, peer).await? {
        return Ok(r);
    }
    let session = viewer(&s, &h).await?;
    let account = archive_account(
        &s,
        session.as_ref(),
        ArchiveResource::Profile(player),
        operation::PROFILE_VIEW,
    )
    .await?;
    let mut p = s
        .updates
        .empire_profile(account, player, q)
        .await
        .map_err(ServiceError::from)?;
    let principal = session
        .as_ref()
        .filter(|v| Some(v.session.account) == account && matches!(v.kind, CredentialKind::Player))
        .and_then(|v| bound_api::principal(&v.session, UniverseId(p.universe)).ok());
    p.display = super::player_profiles::archive_display(&s, &p, principal).await?;
    super::empire_identity::decorate(&s, &mut p).await?;
    super::empire_identity::response(&h, p)
}
pub(super) async fn overview<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path(id): Path<uuid::Uuid>,
) -> Result<Response, Problem> {
    if let Some(r) = budget(&s, &h, peer).await? {
        return Ok(r);
    }
    let mut overview = s
        .updates
        .orbit_profile(
            viewer(&s, &h)
                .await?
                .filter(|v| matches!(v.kind, CredentialKind::Player))
                .map(|v| v.session.account),
            Some(id),
        )
        .await
        .map_err(ServiceError::from)?;
    for p in &mut overview.empires {
        super::empire_identity::decorate(&s, p).await?;
    }
    super::empire_identity::response(&h, overview)
}
pub(super) async fn mine<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
) -> Result<Response, Problem> {
    let account = authenticate(&s, &h, false).await?.account;
    let mut overview = s
        .updates
        .orbit_profile(Some(account), None)
        .await
        .map_err(ServiceError::from)?;
    for p in &mut overview.empires {
        super::empire_identity::decorate(&s, p).await?;
    }
    super::empire_identity::response(&h, overview)
}
pub(super) async fn detail<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path(id): Path<uuid::Uuid>,
) -> Result<Response, Problem> {
    if let Some(r) = budget(&s, &h, peer).await? {
        return Ok(r);
    }
    let account = archive_account(
        &s,
        viewer(&s, &h).await?.as_ref(),
        ArchiveResource::History(id),
        operation::PROFILE_HISTORY,
    )
    .await?;
    let detail = s
        .updates
        .history_detail(account, id, false)
        .await
        .map_err(ServiceError::from)?;
    Ok(bound_api::no_store_json(detail))
}
pub(super) async fn publication<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path(id): Path<uuid::Uuid>,
) -> Result<Response, Problem> {
    if let Some(r) = budget(&s, &h, peer).await? {
        return Ok(r);
    }
    Ok(bound_api::no_store_json(
        s.updates
            .history_detail(None, id, true)
            .await
            .map_err(ServiceError::from)?,
    ))
}
pub(super) async fn edit<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(player): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<ProfileCommand>,
) -> Result<Response, Problem> {
    let verified = authenticate_gameplay(&s, &h, true).await?;
    let account = archive_account(
        &s,
        Some(&verified),
        ArchiveResource::Profile(player),
        permissions::profile_action::classify(&q.action),
    )
    .await?
    .ok_or(ServiceError::Unauthenticated)?;
    q.validate()?;
    if matches!(q.action, ProfileAction::Identity { .. }) {
        let p = s
            .updates
            .empire_profile(Some(account), player, HistoryQuery::default())
            .await
            .map_err(ServiceError::from)?;
        if !p.owner || p.removed || p.closed {
            return Err(ServiceError::NotFound.into());
        }
        let fallback = InsigniaCatalog::default();
        let (catalog, policy) = s
            .customization
            .as_ref()
            .map_or((&fallback, CosmeticPolicy::Unrestricted), |c| {
                (&c.catalog, c.policy)
            });
        let (evidence, observation) = if policy == CosmeticPolicy::Supporter {
            super::empire_identity::evidence(&s, &p).await?
        } else {
            (SupporterEvidence::default(), None)
        };
        let mut catalog = catalog.clone();
        catalog.account_observation = observation;
        let catalog = &catalog;
        s.updates
            .edit_empire_identity(
                account,
                player,
                q,
                IdentityAccess {
                    catalog,
                    policy,
                    evidence,
                },
            )
            .await
            .map_err(ServiceError::from)?;
    } else {
        s.updates
            .edit_empire_profile(account, player, q)
            .await
            .map_err(ServiceError::from)?;
    }
    Ok(bound_api::no_store_json(serde_json::json!({"ok":true})))
}
