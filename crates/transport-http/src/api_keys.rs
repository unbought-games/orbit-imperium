use super::*;
use permissions::Access;
use uuid::Uuid;

async fn owner<S: IdentityStore>(
    s: &HttpState<S>,
    h: &HeaderMap,
    universe: Uuid,
    mutation: bool,
    access: Access,
) -> Result<Principal, Problem> {
    let u = UniverseId(universe);
    let session = authenticate_gameplay(s, h, mutation)
        .await?
        .authorize(u, access)?;
    bound_api::principal(&session, u)
}

pub(super) async fn list<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(u): Path<Uuid>,
) -> Result<Response, Problem> {
    let p = owner(&s, &h, u, false, operation::KEY_LIST).await?;
    let keys = s
        .updates
        .list_player_keys(p)
        .await
        .map_err(ServiceError::from)?;
    Ok(bound_api::no_store_json(keys))
}

pub(super) async fn create<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(u): Path<Uuid>,
    ApiJson(input): ApiJson<PlayerKeyName>,
) -> Result<Response, Problem> {
    let p = owner(&s, &h, u, true, operation::KEY_CREATE).await?;
    let key = issue_player_key(&s.updates, p, input.validated()?).await?;
    Ok((StatusCode::CREATED, bound_api::no_store_json(key)).into_response())
}

pub(super) async fn rename<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path((u, id)): Path<(Uuid, Uuid)>,
    ApiJson(input): ApiJson<PlayerKeyName>,
) -> Result<Response, Problem> {
    let p = owner(&s, &h, u, true, operation::KEY_RENAME).await?;
    let key = s
        .updates
        .rename_player_key(p, id, input.validated()?)
        .await
        .map_err(ServiceError::from)?;
    Ok(bound_api::no_store_json(key))
}

pub(super) async fn revoke<S: IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path((u, id)): Path<(Uuid, Uuid)>,
) -> Result<Response, Problem> {
    let p = owner(&s, &h, u, true, operation::KEY_REVOKE).await?;
    s.updates
        .revoke_player_key(p, id)
        .await
        .map_err(ServiceError::from)?;
    Ok((
        StatusCode::NO_CONTENT,
        [(header::CACHE_CONTROL, "no-store")],
    )
        .into_response())
}
