use super::*;

pub(super) async fn handle<const DISCOVER: bool, S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<QueryContext>,
) -> Result<Response, Problem> {
    let u = UniverseId(id);
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .into_player_session()?;
    bound_api::path_binding(u, q.binding)?;
    let p = bound_api::principal(&session, u)?;
    if (p.account, p.player) != (q.binding.account, q.binding.player) {
        return Err(ServiceError::NotFound.into());
    }
    Ok(bound_api::no_store_json(
        s.updates
            .opening_status(q.binding, DISCOVER)
            .await
            .map_err(ServiceError::from)?,
    ))
}

pub(super) async fn character<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(op): ApiJson<OpeningMail>,
) -> Result<Response, Problem> {
    let key = h
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .filter(|s| {
            s.strip_prefix("s001_").is_some_and(|secret| {
                secret.len() == 64 && secret.bytes().all(|b| b.is_ascii_hexdigit())
            })
        })
        .ok_or(ServiceError::Unauthenticated)?;
    Ok(bound_api::no_store_json(
        s.updates
            .opening_mail(UniverseId(id), &token_digest(key), op)
            .await
            .map_err(ServiceError::from)?,
    ))
}
pub(super) async fn salvage<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<SalvageRequest>,
) -> Result<Response, Problem> {
    let u = UniverseId(id);
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .into_player_session()?;
    let b = q.context.binding;
    bound_api::path_binding(u, b)?;
    let p = bound_api::principal(&session, u)?;
    if (p.account, p.player) != (b.account, b.player) {
        return Err(ServiceError::NotFound.into());
    }
    Ok(bound_api::no_store_json(
        s.updates
            .opening_salvage(b, q.action)
            .await
            .map_err(ServiceError::from)?,
    ))
}
