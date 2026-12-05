use super::bound_api::{no_store_json, path_binding, principal};
use super::*;

pub(super) fn requested(headers: &HeaderMap) -> bool {
    headers
        .get("x-orbit-live-chat")
        .is_some_and(|value| value == "1")
}

// Installed bundles and native clients validate a closed list of capabilities.
pub(super) fn omit_legacy_bootstrap_capability(value: &mut serde_json::Value) {
    if let Some(capabilities) = value
        .pointer_mut("/result/game/snapshot/view/capabilities")
        .and_then(serde_json::Value::as_array_mut)
    {
        capabilities.retain(|entry| entry["capability"] != "LiveChat");
    }
}

pub(super) async fn query<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<ChatQueryRequest>,
) -> Result<Response, Problem> {
    let u = UniverseId(id);
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .authorize(u, permissions::chat_query::classify(&q.query))?;
    path_binding(u, q.context.binding)?;
    s.game.require_protocol(session.account, u, 4).await?;
    Ok(no_store_json(
        s.game.chat_query(principal(&session, u)?, q).await?,
    ))
}
pub(super) async fn command<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<ChatCommandRequest>,
) -> Result<Response, Problem> {
    let u = UniverseId(id);
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .authorize(u, permissions::chat_action::classify(&q.action))?;
    path_binding(u, q.context.binding)?;
    s.game.require_protocol(session.account, u, 4).await?;
    Ok(no_store_json(
        s.game.chat_command(principal(&session, u)?, q).await?,
    ))
}
