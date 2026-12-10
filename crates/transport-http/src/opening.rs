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
