//! Stateless, empire-key-only MCP on the same gameplay router as direct V1 clients.
mod dispatch;
use super::*;
use axum::{
    extract::Request,
    http::{HeaderValue, request::Parts},
    middleware::{self, Next},
};
use orbit_application::player_permissions::{
    Access, CredentialKind, GROUPS, PlayerAccessPolicy, ROUTES,
};
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    model::*,
    service::RequestContext,
    transport::{
        StreamableHttpServerConfig, StreamableHttpService,
        streamable_http_server::session::local::LocalSessionManager,
    },
};
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Operation {
    tool: Tool,
    method: String,
    path: String,
    context: dispatch::ContextKind,
    query: Vec<String>,
}
static OPERATIONS: LazyLock<Vec<Operation>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("catalog.json")).expect("generated gameplay tool catalog")
});

#[derive(Clone)]
struct Caller {
    authorization: HeaderValue,
    universe: UniverseId,
    kind: CredentialKind,
    policy: PlayerAccessPolicy,
}
impl Caller {
    fn allows(&self, op: &Operation) -> bool {
        let Some(route) = ROUTES
            .iter()
            .find(|r| r.path == op.path && r.method == op.method)
        else {
            return false;
        };
        let permits = |a| self.policy.authorize(&self.kind, a).is_ok();
        if op.context != dispatch::ContextKind::None && !permits(operation::EMPIRE_BINDING) {
            return false;
        }
        match route.access {
            Access::Cases(group) => GROUPS
                .iter()
                .find(|(name, _)| *name == group)
                .is_some_and(|(_, cases)| cases.iter().any(|(_, a)| permits(*a))),
            access => permits(access),
        }
    }
    fn from_request(ctx: &RequestContext<RoleServer>) -> Result<&Self, ErrorData> {
        ctx.extensions
            .get::<Parts>()
            .and_then(|p| p.extensions.get())
            .ok_or_else(|| ErrorData::internal_error("Missing authenticated request", None))
    }
}

async fn authenticate<S: IdentityStore>(
    State(store): State<S>,
    mut req: Request,
    next: Next,
) -> Result<Response, Problem> {
    let unauthorized = || {
        (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Bearer realm=\"Orbit\"")],
        )
            .into_response()
    };
    let Some(bearer) = req.headers().get(header::AUTHORIZATION) else {
        return Ok(unauthorized());
    };
    let Some(key) = bearer
        .to_str()
        .ok()
        .and_then(|s| s.strip_prefix("Bearer "))
        .filter(|s| s.starts_with(PLAYER_KEY_PREFIX) && s.len() <= 256)
    else {
        return Ok(unauthorized());
    };
    let Some(key) = store
        .authenticate_player_key(&token_digest(key))
        .await
        .map_err(ServiceError::from)?
    else {
        return Ok(unauthorized());
    };
    let [membership] = key.session.memberships.as_slice() else {
        return Err(ServiceError::Forbidden.into());
    };
    let mut authorization = bearer.clone();
    authorization.set_sensitive(true);
    let caller = Caller {
        authorization,
        universe: membership.universe,
        kind: CredentialKind::Delegated(key.grant),
        policy: membership
            .player_access
            .clone()
            .ok_or(ServiceError::Unavailable)?,
    };
    if !OPERATIONS.iter().any(|op| caller.allows(op)) {
        return Err(ServiceError::Forbidden.into());
    }
    req.extensions_mut().insert(caller);
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

#[derive(Clone)]
struct GameplayMcp(Router);
impl ServerHandler for GameplayMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(
            Implementation::new("Orbit Imperium", env!("CARGO_PKG_VERSION")),
        )
    }
    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        ctx: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let caller = Caller::from_request(&ctx)?;
        Ok(ListToolsResult::with_all_items(
            OPERATIONS
                .iter()
                .filter(|op| caller.allows(op))
                .map(|op| op.tool.clone())
                .collect(),
        ))
    }
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        ctx: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let caller = Caller::from_request(&ctx)?;
        let op = OPERATIONS
            .iter()
            .find(|op| op.tool.name == request.name)
            .ok_or_else(|| ErrorData::invalid_params("Unknown gameplay tool", None))?;
        if !caller.allows(op) {
            return Ok(CallToolResult::structured_error(
                serde_json::json!({"status":403,"code":"Forbidden"}),
            )
            .into());
        }
        Ok(
            dispatch::call(&self.0, caller, op, request.arguments.unwrap_or_default())
                .await?
                .into(),
        )
    }
}

pub fn with_gameplay_mcp<S>(api: Router, store: S, origin: &str, enabled: bool) -> Router
where
    S: IdentityStore + Clone + Send + Sync + 'static,
{
    if !enabled {
        return api.route(
            "/mcp",
            axum::routing::any(|| async { StatusCode::NOT_FOUND }),
        );
    }
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_allowed_hosts([origin.split_once("://").expect("validated origin").1])
        .with_allowed_origins([origin]);
    let handler = GameplayMcp(api.clone());
    let service = StreamableHttpService::new(
        move || Ok(handler.clone()),
        Arc::new(LocalSessionManager::default()),
        config,
    );
    api.merge(
        Router::new()
            .route_service("/mcp", service)
            .route_layer(middleware::from_fn_with_state(store, authenticate::<S>)),
    )
}
