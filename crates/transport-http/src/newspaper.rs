use super::{
    bound_api::{no_store_json, path_binding, principal},
    *,
};
use axum::extract::Query;
use uuid::Uuid;

mod markdown;
mod mentions;
mod printed;

pub(super) fn routes<S>() -> Router<Arc<HttpState<S>>>
where
    S: GameStore + IdentityStore + Send + Sync + 'static,
{
    Router::new()
        .route(
            "/v1/public/universes/{id}/newspaper/art/{clipping}",
            get(illustration::<S>),
        )
        .route(
            "/v1/public/universes/{id}/newspaper/sections/articles",
            get(section_articles::<S>),
        )
        .route("/v1/universes/{id}/newspaper/query", post(query::<S>))
        .route(
            "/v1/universes/{id}/newspaper/commands",
            post(command::<S>).layer(DefaultBodyLimit::max(32 * 1024)),
        )
        .route(
            "/v1/public/universes/{id}/newspaper/authors",
            get(authors::<S>),
        )
        .route(
            "/v1/public/universes/{id}/newspaper/authors/{author}",
            get(author::<S>),
        )
        .route("/newspaper/{id}/sections", get(section_html::<S>))
        .route("/newspaper/{id}/authors", get(directory_html::<S>))
        .route("/newspaper/{id}/editions/{edition}", get(edition_html::<S>))
        .route("/newspaper/{id}/authors/{author}", get(author_html::<S>))
        .route(
            "/v1/public/universes/{id}/newspaper/editions",
            get(editions::<S>),
        )
        .route(
            "/v1/public/universes/{id}/newspaper/editions/{edition}",
            get(edition::<S>),
        )
        .route(
            "/v1/public/universes/{id}/newspaper/clippings/{clipping}",
            get(clipping::<S>),
        )
        .route(
            "/v1/public/universes/{id}/newspaper/clippings/{clipping}/corrections",
            get(corrections::<S>),
        )
        .route(
            "/newspaper/{id}/clippings/{clipping}",
            get(clipping_html::<S>),
        )
}
async fn illustration<S: GameStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path((universe, clipping)): Path<(Uuid, Uuid)>,
) -> Result<Response, Problem> {
    enabled(&s)?;
    let key = s
        .updates
        .press_art_object_key(UniverseId(universe), clipping)
        .await
        .map_err(ServiceError::from)?;
    let assets = &s
        .customization
        .as_ref()
        .ok_or(ServiceError::Unavailable)?
        .assets;
    let bytes = assets
        .read_bounded(&key, 8 * 1024 * 1024)
        .await
        .map_err(|_| ServiceError::Unavailable)?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/webp"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response())
}
fn enabled<S: GameStore>(s: &HttpState<S>) -> Result<(), Problem> {
    if s.updates.newspaper_enabled() {
        Ok(())
    } else {
        Err(ServiceError::NotFound.into())
    }
}
async fn authenticated<S: GameStore + IdentityStore>(
    s: &HttpState<S>,
    headers: &HeaderMap,
    u: UniverseId,
    b: Binding,
    access: permissions::Access,
) -> Result<Principal, Problem> {
    enabled(s)?;
    let verified = authenticate_gameplay(s, headers, true).await?;
    path_binding(u, b)?;
    s.game
        .require_protocol(verified.session.account, u, 4)
        .await?;
    // Existing press filings reject appearance sharing without an attached report as a conflict.
    if access == permissions::Access::Unsupported {
        return Err(ServiceError::Conflict.into());
    }
    verified.require(u, access)?;
    principal(&verified.session, u)
}
async fn query<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    ApiJson(q): ApiJson<PressQueryRequest>,
) -> Result<Response, Problem> {
    let p = authenticated(
        &s,
        &h,
        UniverseId(id),
        q.context.binding,
        permissions::press_query::classify(&q.query),
    )
    .await?;
    let mut view = s.game.press_query(p, q).await?;
    if h.get("x-orbit-press-mentions").is_some_and(|v| v == "1") {
        mentions::decorate(&s, UniverseId(id), &mut view.mentions).await;
    } else {
        view.mentions.clear();
    }
    Ok(no_store_json(view))
}
async fn command<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    ApiJson(q): ApiJson<PressCommandRequest>,
) -> Result<Response, Problem> {
    let p = authenticated(
        &s,
        &h,
        UniverseId(id),
        q.context.binding,
        permissions::press_action::classify(&q.action),
    )
    .await?;
    Ok(no_store_json(s.game.press_command(p, q).await?))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Archive {
    before: Option<i64>,
    limit: Option<u32>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthorPage {
    before: Option<Uuid>,
    limit: Option<u32>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionArchive {
    section: String,
    before: Option<Uuid>,
    limit: Option<u32>,
}
async fn section_articles<S: GameStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path(u): Path<Uuid>,
    Query(q): Query<SectionArchive>,
) -> Result<Response, Problem> {
    enabled(&s)?;
    Ok(no_store_json(
        s.game
            .press_public(
                UniverseId(u),
                PublicPressQuery::SectionArticles {
                    section: q.section,
                    before: q.before,
                    limit: q.limit.unwrap_or(24),
                },
            )
            .await?,
    ))
}
async fn authors<S: GameStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path(u): Path<Uuid>,
    Query(q): Query<AuthorPage>,
) -> Result<Response, Problem> {
    enabled(&s)?;
    Ok(no_store_json(
        s.game
            .press_public(
                UniverseId(u),
                PublicPressQuery::Authors {
                    before: q.before,
                    limit: q.limit.unwrap_or(24),
                },
            )
            .await?,
    ))
}
async fn author<S: GameStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path((u, id)): Path<(Uuid, Uuid)>,
    Query(q): Query<AuthorPage>,
) -> Result<Response, Problem> {
    enabled(&s)?;
    Ok(no_store_json(
        s.game
            .press_public(
                UniverseId(u),
                PublicPressQuery::Author {
                    id,
                    before: q.before,
                    limit: q.limit.unwrap_or(24),
                },
            )
            .await?,
    ))
}
#[derive(Deserialize)]
struct SectionPage {
    name: String,
    before: Option<Uuid>,
}
async fn section_html<S: GameStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path(u): Path<Uuid>,
    Query(q): Query<SectionPage>,
) -> Result<Response, Problem> {
    use crate::location_card::escape;
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};

    enabled(&s)?;
    let PublicPressView::SectionArticles(page) = s
        .game
        .press_public(
            UniverseId(u),
            PublicPressQuery::SectionArticles {
                section: q.name.clone(),
                before: q.before,
                limit: 1,
            },
        )
        .await?
    else {
        return Err(ServiceError::InvariantFailure.into());
    };
    let title = page
        .items
        .first()
        .map_or("Section archive", |item| item.section.trim());
    let title = escape(title);
    let name = utf8_percent_encode(q.name.trim(), NON_ALPHANUMERIC);
    let origin = escape(s.config.origin.trim_end_matches('/'));
    let metadata = format!(
        r#"<title>{title} · Newspaper</title><meta property="og:type" content="website"><meta property="og:title" content="{title} · Newspaper"><meta property="og:url" content="{origin}/newspaper/{u}/sections?name={name}">"#
    );
    Ok(page_response(render_metadata(
        &page_template(&s.config.assets).await?,
        &metadata,
    )?))
}

async fn directory_html<S: GameStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path(u): Path<Uuid>,
) -> Result<Response, Problem> {
    enabled(&s)?;
    s.game
        .press_public(
            UniverseId(u),
            PublicPressQuery::Authors {
                before: None,
                limit: 1,
            },
        )
        .await?;
    let origin = crate::location_card::escape(s.config.origin.trim_end_matches('/'));
    let metadata = format!(
        r#"<title>Newspaper staff archive</title><meta property="og:type" content="website"><meta property="og:title" content="Newspaper staff archive"><meta property="og:url" content="{origin}/newspaper/{u}/authors">"#
    );
    Ok(page_response(render_metadata(
        &page_template(&s.config.assets).await?,
        &metadata,
    )?))
}

async fn edition_html<S: GameStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path((u, id)): Path<(Uuid, Uuid)>,
) -> Result<Response, Problem> {
    use crate::location_card::escape;
    enabled(&s)?;
    let PublicPressView::Edition(edition) = s
        .game
        .press_public(UniverseId(u), PublicPressQuery::Edition(id))
        .await?
    else {
        return Err(ServiceError::InvariantFailure.into());
    };
    let masthead = escape(&edition.summary.masthead);
    let headline = escape(&press_inline_text(&edition.summary.headline));
    let number = edition.summary.number;
    let origin = escape(s.config.origin.trim_end_matches('/'));
    let metadata = format!(
        r#"<title>{masthead} · No. {number}</title><meta property="og:title" content="{masthead} · No. {number}"><meta property="og:description" content="{headline}"><meta property="og:url" content="{origin}/newspaper/{u}/editions/{id}">"#
    );
    Ok(page_response(render_metadata(
        &page_template(&s.config.assets).await?,
        &metadata,
    )?))
}
async fn author_html<S: GameStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path((u, id)): Path<(Uuid, Uuid)>,
) -> Result<Response, Problem> {
    use crate::location_card::escape;
    enabled(&s)?;
    let PublicPressView::Author(profile) = s
        .game
        .press_public(
            UniverseId(u),
            PublicPressQuery::Author {
                id,
                before: None,
                limit: 1,
            },
        )
        .await?
    else {
        return Err(ServiceError::InvariantFailure.into());
    };
    let title = escape(&profile.author.byline);
    let desc = escape(&profile.author.bio);
    let origin = escape(s.config.origin.trim_end_matches('/'));
    let metadata = format!(
        r#"<title>{title} · Newspaper</title><meta name="description" content="{desc}"><meta property="og:type" content="profile"><meta property="og:title" content="{title}"><meta property="og:description" content="{desc}"><meta property="og:url" content="{origin}/newspaper/{u}/authors/{id}"><meta name="twitter:card" content="summary">"#
    );
    let template = page_template(&s.config.assets).await?;
    Ok(page_response(render_metadata(&template, &metadata)?))
}
async fn editions<S: GameStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path(id): Path<Uuid>,
    Query(a): Query<Archive>,
) -> Result<Response, Problem> {
    enabled(&s)?;
    Ok(no_store_json(
        s.game
            .press_public(
                UniverseId(id),
                PublicPressQuery::Editions {
                    before: a.before,
                    limit: a.limit.unwrap_or(20),
                },
            )
            .await?,
    ))
}
async fn edition<S: GameStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path((u, id)): Path<(Uuid, Uuid)>,
) -> Result<Response, Problem> {
    enabled(&s)?;
    Ok(no_store_json(
        s.game
            .press_public(UniverseId(u), PublicPressQuery::Edition(id))
            .await?,
    ))
}
async fn clipping<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path((u, id)): Path<(Uuid, Uuid)>,
) -> Result<Response, Problem> {
    enabled(&s)?;
    let PublicPressView::Clipping(mut article) = s
        .game
        .press_public(UniverseId(u), PublicPressQuery::Clipping(id))
        .await?
    else {
        return Err(ServiceError::InvariantFailure.into());
    };
    if h.get("x-orbit-press-mentions").is_some_and(|v| v == "1") {
        mentions::decorate(&s, UniverseId(u), &mut article.mentions).await;
    } else {
        article.mentions.clear();
    }
    Ok(no_store_json(article))
}
async fn corrections<S: GameStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path((universe, clipping)): Path<(Uuid, Uuid)>,
) -> Result<Response, Problem> {
    enabled(&s)?;
    Ok(no_store_json(
        s.game
            .press_public(
                UniverseId(universe),
                PublicPressQuery::Corrections(clipping),
            )
            .await?,
    ))
}
async fn clipping_html<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path((u, id)): Path<(Uuid, Uuid)>,
) -> Result<Response, Problem> {
    enabled(&s)?;
    let PublicPressView::Clipping(mut article) = s
        .game
        .press_public(UniverseId(u), PublicPressQuery::Clipping(id))
        .await?
    else {
        return Err(ServiceError::InvariantFailure.into());
    };
    let (edition, corrections) = tokio::try_join!(
        s.game
            .press_public(UniverseId(u), PublicPressQuery::Edition(article.edition)),
        s.game
            .press_public(UniverseId(u), PublicPressQuery::Corrections(id)),
    )?;
    let (PublicPressView::Edition(edition), PublicPressView::Corrections(corrections)) =
        (edition, corrections)
    else {
        return Err(ServiceError::InvariantFailure.into());
    };
    mentions::decorate(&s, UniverseId(u), &mut article.mentions).await;
    let html = printed::render(
        &page_template(&s.config.assets).await?,
        s.config.origin.trim_end_matches('/'),
        u,
        &article,
        &edition.summary,
        &corrections,
    )?;
    Ok(page_response(html))
}
async fn page_template(assets: &str) -> Result<String, ServiceError> {
    tokio::fs::read_to_string(std::path::Path::new(assets).join("index.html"))
        .await
        .map_err(|_| ServiceError::Unavailable)
}
fn page_response(html: String) -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        html,
    )
        .into_response()
}
fn render_metadata(template: &str, metadata: &str) -> Result<String, ServiceError> {
    let mut html = template.to_owned();
    let start = html
        .find("<!--orbit-page-metadata:start-->")
        .ok_or(ServiceError::InvariantFailure)?;
    let end = html[start..]
        .find("<!--orbit-page-metadata:end-->")
        .ok_or(ServiceError::InvariantFailure)?
        + start
        + "<!--orbit-page-metadata:end-->".len();
    html.replace_range(start..end, metadata);
    bootstrap_html::render_bootstrap_html(
        &html,
        &Bootstrap {
            version: 1,
            signup_enabled: false,
            result: BootstrapResult::Anonymous,
        },
    )
}
