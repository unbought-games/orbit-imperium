//! Remove this router once the official bot runner has switched to /v1.
use super::*;

pub(super) fn router<S>() -> Router<Arc<HttpState<S>>>
where
    S: GameStore + IdentityStore + UpdateStore + Clone + Send + Sync + 'static,
{
    Router::new()
        .route("/api/auth/login", get(oidc::login::<S>))
        .route("/api/v1/session", get(session::<S>))
        .route("/api/auth/enroll", post(oidc::enroll::<S>))
        .route(
            "/api/v4/universes/{id}/binding",
            get(gameplay::binding::<S>),
        )
        .route("/api/v4/universes/{id}/bot-status", get(bots::status::<S>))
        .route("/api/v4/universes/{id}/bot-retire", post(bots::retire::<S>))
        .route(
            "/api/v4/universes/{id}/overview",
            post(gameplay::overview::<S>),
        )
        .route("/api/v4/universes/{id}/world", post(gameplay::query::<S>))
        .route(
            "/api/v4/universes/{id}/settings",
            post(gameplay::settings::<S>),
        )
        .route(
            "/api/v4/universes/{id}/progression-options",
            post(gameplay::options::<S>),
        )
        .route(
            "/api/v4/universes/{id}/reports",
            post(gameplay::reports::<S>),
        )
        .route(
            "/api/v4/universes/{id}/reports/{report}",
            post(gameplay::report::<S>),
        )
        .route(
            "/api/v4/universes/{id}/combat-simulation",
            post(simulation::simulate::<S>),
        )
        .route(
            "/api/v4/universes/{id}/machine/commands",
            post(bots::commands::<S>),
        )
        .route(
            "/api/v4/universes/{id}/commands",
            post(gameplay::commands::<S>),
        )
        .route(
            "/api/v4/universes/{id}/commands/{command}",
            get(gameplay::receipt::<S>),
        )
}
