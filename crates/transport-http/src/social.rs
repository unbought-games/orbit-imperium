use super::bound_api::{no_store_json, path_binding, principal};
use super::*;

pub(super) async fn query<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<SocialQueryRequest>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true).await?.authorize(
        UniverseId(id),
        permissions::social_query::classify(&q.query),
    )?;
    let u = UniverseId(id);
    path_binding(u, q.context.binding)?;
    s.game.require_protocol(session.account, u, 4).await?;
    Ok(no_store_json(
        s.game.social_query(principal(&session, u)?, q).await?,
    ))
}
pub(super) async fn command<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<SocialCommandRequest>,
) -> Result<Response, Problem> {
    let u = UniverseId(id);
    let verified = authenticate_gameplay(&s, &h, true).await?;
    if let Some((targets, archive)) = q.action.inbox_move() {
        for target in targets {
            let access = if archive {
                permissions::archive_inbox::classify(target)
            } else {
                permissions::restore_inbox::classify(target)
            };
            verified.require(u, access)?;
        }
    } else {
        verified.require(u, permissions::social_action::classify(&q.action))?;
    }
    let session = verified.session;
    path_binding(u, q.context.binding)?;
    s.game.require_protocol(session.account, u, 4).await?;
    Ok(no_store_json(
        s.game.social_command(principal(&session, u)?, q).await?,
    ))
}
