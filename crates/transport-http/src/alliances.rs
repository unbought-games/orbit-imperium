use super::bound_api::{no_store_json, path_binding, principal};
use super::*;
use axum::extract::Query;

pub(super) async fn query<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<AllianceQueryRequest>,
) -> Result<Response, Problem> {
    let verified = authenticate_gameplay(&s, &h, true).await?;
    let legacy = legacy_war_client(&verified.kind, &h);
    let session = verified.authorize(
        UniverseId(id),
        permissions::alliance_query::classify(&q.query),
    )?;
    let u = UniverseId(id);
    path_binding(u, q.context.binding)?;
    s.game.require_protocol(session.account, u, 4).await?;
    let mut view = s.game.alliance_query(principal(&session, u)?, q).await?;
    if legacy && let Some(detail) = &mut view.alliance {
        hide_war_permissions(detail);
    }
    for summary in &mut view.directory {
        if let Some(identity) = &mut summary.visual_identity {
            super::alliance_media::effective_identity(&s, summary.id, identity).await;
        }
    }
    if let Some(detail) = &mut view.alliance {
        if let Some(identity) = &mut detail.summary.visual_identity {
            super::alliance_media::effective_identity(&s, detail.summary.id, identity).await;
        }
        if let Some(presentation) = &mut detail.presentation {
            super::alliance_media::effective_identity(
                &s,
                detail.summary.id,
                &mut presentation.public.identity,
            )
            .await;
        }
    }
    if !presentation_enabled(&h) {
        for summary in &mut view.directory {
            summary.visual_identity = None;
        }
        if let Some(detail) = &mut view.alliance {
            detail.presentation = None;
            detail.summary.visual_identity = None;
        }
    }
    super::alliance_media::response(&s, &h, view)
}
pub(super) async fn command<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<AllianceCommandRequest>,
) -> Result<Response, Problem> {
    let verified = authenticate_gameplay(&s, &h, true).await?;
    let legacy = legacy_war_client(&verified.kind, &h);
    let session = verified.authorize(
        UniverseId(id),
        permissions::alliance_action::classify(&q.action),
    )?;
    let u = UniverseId(id);
    path_binding(u, q.context.binding)?;
    s.game.require_protocol(session.account, u, 4).await?;
    let actor = principal(&session, u)?;
    if legacy {
        protect_legacy_role_edit(&s.game, actor, &q).await?;
    }
    super::alliance_media::validate_crest(&s, &q).await?;
    Ok(no_store_json(s.game.alliance_command(actor, q).await?))
}
pub(super) async fn public<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path((universe, id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Response, Problem> {
    super::bots::public_access(&s, &h, Some(UniverseId(universe))).await?;
    let source = login_source(peer.map(|Extension(ConnectInfo(address))| address));
    if let Err(retry) = s.alliance_public_budget.lock().await.admit(
        source,
        &source.to_string(),
        120,
        Instant::now(),
    ) {
        return Ok(rate_limited(retry));
    }
    let mut data = s.game.public_alliance(UniverseId(universe), id).await?;
    if let Some(p) = &mut data.presentation {
        super::alliance_media::effective_identity(&s, data.summary.id, &mut p.identity).await;
        data.summary.visual_identity = Some(p.identity.clone());
    }
    legacy_public(&h, &mut data);
    let mut response = super::alliance_media::response(&s, &h, data)?;
    response
        .headers_mut()
        .insert("x-robots-tag", "noindex".parse().expect("static header"));
    Ok(response)
}

pub(super) async fn public_budget<S: GameStore + IdentityStore>(
    s: &HttpState<S>,
    h: &HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    universe: UniverseId,
) -> Option<Response> {
    if let Err(problem) = super::bots::public_access(s, h, Some(universe)).await {
        return Some(problem.into_response());
    }
    let source = login_source(peer.map(|Extension(ConnectInfo(address))| address));
    s.alliance_public_budget
        .lock()
        .await
        .admit(source, &source.to_string(), 120, Instant::now())
        .err()
        .map(rate_limited)
}
pub(super) async fn directory<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path(universe): Path<uuid::Uuid>,
    Query(query): Query<RecruitmentSearch>,
) -> Result<Response, Problem> {
    if let Some(response) = public_budget(&s, &h, peer, UniverseId(universe)).await {
        return Ok(response);
    }
    let mut data = s
        .game
        .recruitment_directory(UniverseId(universe), query)
        .await?;
    for alliance in &mut data.alliances {
        if let Some(identity) = &mut alliance.summary.visual_identity {
            super::alliance_media::effective_identity(&s, alliance.summary.id, identity).await;
        }
        if let Some(p) = &mut alliance.presentation {
            super::alliance_media::effective_identity(&s, alliance.summary.id, &mut p.identity)
                .await;
            alliance.summary.visual_identity = Some(p.identity.clone());
        }
        legacy_public(&h, alliance);
    }
    super::alliance_media::response(&s, &h, data)
}
pub(super) async fn invitation<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    Path((universe, token)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Response, Problem> {
    if let Some(response) = public_budget(&s, &h, peer, UniverseId(universe)).await {
        return Ok(response);
    }
    let mut data = s
        .game
        .alliance_invitation(UniverseId(universe), token)
        .await?;
    if let Some(p) = &mut data.presentation {
        super::alliance_media::effective_identity(&s, data.summary.id, &mut p.identity).await;
        data.summary.visual_identity = Some(p.identity.clone());
    }
    legacy_public(&h, &mut data);
    super::alliance_media::response(&s, &h, data)
}

/// Interactive releases prior to Alliance Wars use a closed permission enum
/// and require a player sender for every circular. Programmatic integrations
/// use the published API shape unless authenticating as an interactive player.
pub(super) fn legacy_war_client(kind: &permissions::CredentialKind, h: &HeaderMap) -> bool {
    matches!(kind, permissions::CredentialKind::Player)
        && h.get("x-orbit-alliance-wars").and_then(|v| v.to_str().ok()) != Some("1")
}

fn hide_war_permissions(detail: &mut AllianceDetail) {
    let hide =
        |list: &mut Vec<AlliancePermission>| list.retain(|p| *p != AlliancePermission::ManageWars);
    hide(&mut detail.permissions);
    hide(&mut detail.grantable_permissions);
    for role in detail.roles.iter_mut().flatten() {
        hide(&mut role.permissions);
        hide(&mut role.grantable_permissions);
    }
}

async fn protect_legacy_role_edit<S: GameStore>(
    game: &GameService<S>,
    actor: Principal,
    q: &AllianceCommandRequest,
) -> Result<(), Problem> {
    let AllianceAction::SaveRole {
        alliance,
        role: Some(role),
        ..
    } = &q.action
    else {
        return Ok(());
    };
    // A SaveRole replaces two complete permission lists. The old editor could
    // never display the war bit. Its revision precondition prevents a racing
    // grant between this read and the write. Let stale requests reach normal
    // receipt replay (or the store's revision conflict).
    let view = game
        .alliance_query(
            actor,
            AllianceQueryRequest {
                context: q.context.clone(),
                query: AllianceQuery::Mine,
            },
        )
        .await?;
    if let Some(detail) = view.alliance
        && detail.summary.id == *alliance
        && Some(detail.revision) == q.expected_revision
        && detail.roles.iter().flatten().any(|r| {
            r.id == *role
                && (r.permissions.contains(&AlliancePermission::ManageWars)
                    || r.grantable_permissions
                        .contains(&AlliancePermission::ManageWars))
        })
    {
        return Err(ServiceError::UnsupportedProtocol.into());
    }
    Ok(())
}

fn presentation_enabled(h: &HeaderMap) -> bool {
    h.get("x-orbit-alliance-presentation")
        .and_then(|v| v.to_str().ok())
        == Some("1")
}
fn legacy_public(h: &HeaderMap, p: &mut PublicAlliance) {
    if !presentation_enabled(h) {
        p.presentation = None;
        p.summary.visual_identity = None;
    }
}
