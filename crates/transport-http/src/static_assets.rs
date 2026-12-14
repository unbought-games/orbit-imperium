use super::{HttpState, bootstrap::prepare_bootstrap_for, bootstrap_html::render_bootstrap_html};
use axum::{
    Router,
    body::Body,
    extract::{Request, State},
    http::{HeaderMap, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use orbit_application::{Bootstrap, GameStore, IdentityStore};
use std::{future::Future, path::PathBuf, pin::Pin, sync::Arc};
use tower_http::services::{ServeDir, ServeFile};
type Prepare = Arc<
    dyn Fn(HeaderMap, Option<String>) -> Pin<Box<dyn Future<Output = Bootstrap> + Send>>
        + Send
        + Sync,
>;
#[derive(Clone)]
struct StaticAssets {
    files: ServeDir,
    sitemap: Arc<str>,
    docs_not_found: ServeFile,
    wiki_not_found: ServeFile,
    index: PathBuf,
    homepage: PathBuf,
    homepage_closed: PathBuf,
    prepare: Prepare,
    origin: String,
}
pub(super) fn router<S: GameStore + IdentityStore + Send + Sync + 'static>(
    state: Arc<HttpState<S>>,
) -> Router {
    let assets = state.config.assets.clone();
    router_with(
        assets,
        state.config.origin.clone(),
        Arc::new(move |headers, universe| {
            let state = state.clone();
            Box::pin(
                async move { prepare_bootstrap_for(&state, &headers, universe.as_deref()).await },
            )
        }),
    )
}
fn router_with(assets: String, origin: String, prepare: Prepare) -> Router {
    Router::new().fallback(serve).with_state(StaticAssets {
        sitemap: super::home_seo::sitemap(&assets, &origin).into(),
        files: ServeDir::new(&assets).append_index_html_on_directories(false),
        wiki_not_found: ServeFile::new(PathBuf::from(&assets).join("wiki/404.html")),
        docs_not_found: ServeFile::new(PathBuf::from(&assets).join("docs/404.html")),
        index: PathBuf::from(&assets).join("index.html"),
        homepage: PathBuf::from(&assets).join("homepage.html"),
        homepage_closed: PathBuf::from(assets).join("homepage-closed.html"),
        prepare,
        origin,
    })
}
async fn serve(State(mut assets): State<StaticAssets>, request: Request) -> Response {
    let Ok(path) = percent_encoding::percent_decode_str(request.uri().path()).decode_utf8() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let public_document = path.starts_with("/reports/shared/")
        || path.starts_with("/alliances/")
        || path == "/alliances"
        || path.starts_with("/invite/")
        || path.starts_with("/profiles/")
        || path.starts_with("/commemorations/")
        || path == "/profile";
    let namespace = path.split('/').nth(1).unwrap_or_default();
    if matches!(namespace, "api" | "v1" | "health")
        || matches!(path.as_ref(), "/homepage.html" | "/homepage-closed.html")
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    if request.method() != Method::GET && request.method() != Method::HEAD {
        return (
            StatusCode::METHOD_NOT_ALLOWED,
            [(header::ALLOW, "GET, HEAD")],
        )
            .into_response();
    }
    if let Some((content_type, body)) =
        super::home_seo::discovery(&path, &assets.origin, &assets.sitemap)
    {
        return public_response(request.method() == Method::HEAD, content_type, body);
    }
    let entry = path == "/" || path == "/index.html";
    let docs = matches!(namespace, "docs" | "wiki");
    let extensionless = !path.split('/').any(|p| p.contains('.'));
    let ui = !docs && namespace != "assets" && extensionless;
    // A real extensionless public asset keeps its file semantics. Only missing
    // UI paths fall back to the personalized entry document.
    if ui && !entry {
        let mut asset_request = Request::new(Body::empty());
        *asset_request.method_mut() = request.method().clone();
        *asset_request.uri_mut() = request.uri().clone();
        *asset_request.headers_mut() = request.headers().clone();
        match assets.files.try_call(asset_request).await {
            Ok(response) if response.status() != StatusCode::NOT_FOUND => {
                return response.into_response();
            }
            Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            _ => {}
        }
    }
    if entry || ui {
        let head = request.method() == Method::HEAD;
        let body = if head {
            String::new()
        } else {
            let mut template = match tokio::fs::read_to_string(&assets.index).await {
                Ok(t) => t,
                Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            };
            let bootstrap = if public_document {
                Bootstrap {
                    version: 1,
                    signup_enabled: false,
                    result: orbit_application::BootstrapResult::Anonymous,
                }
            } else {
                let universe = path
                    .strip_prefix("/u/")
                    .and_then(|route| route.split('/').next())
                    .map(str::to_owned);
                (assets.prepare)(request.headers().clone(), universe).await
            };
            if entry
                && matches!(
                    bootstrap.result,
                    orbit_application::BootstrapResult::Anonymous
                )
            {
                // Older/custom asset builds retain the regular entry as a safe fallback.
                let homepage = if bootstrap.signup_enabled {
                    &assets.homepage
                } else {
                    &assets.homepage_closed
                };
                match tokio::fs::read_to_string(homepage).await {
                    Ok(homepage) => template = homepage,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                    Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            }
            match render_bootstrap_html(&template, &bootstrap) {
                Ok(html)
                    if entry
                        && matches!(
                            bootstrap.result,
                            orbit_application::BootstrapResult::Anonymous
                        ) =>
                {
                    super::home_seo::decorate(html, &assets.origin)
                }
                Ok(html) => html,
                Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            }
        };
        let mut response = (
            [
                (header::CONTENT_TYPE, "text/html"),
                (header::CACHE_CONTROL, "private, no-store"),
                (header::VARY, "Cookie"),
            ],
            Body::from(body),
        )
            .into_response();
        if !entry {
            response
                .headers_mut()
                .insert("x-robots-tag", "noindex".parse().unwrap());
        }
        if public_document {
            response.headers_mut().insert(
                "x-robots-tag",
                "noindex, nofollow, noarchive".parse().unwrap(),
            );
            response
                .headers_mut()
                .insert("referrer-policy", "no-referrer".parse().unwrap());
        }
        return response;
    }
    // Both static sites own their directory indexes and 404 pages.
    let doc_page = docs
        && extensionless
        && !matches!(
            path.split('/').nth(2),
            Some("api" | "_astro" | "_fumapress" | "pagefind")
        );
    // ServeDir owns path validation, slash redirects and missing pages. The
    // on-disk validators and byte ranges don't describe origin-expanded HTML.
    let wiki = namespace == "wiki";
    let wiki_html = wiki && (doc_page || path.ends_with("/index.html"));
    let head = request.method() == Method::HEAD;
    let mut request = request;
    if wiki_html {
        *request.method_mut() = Method::GET;
        request.headers_mut().remove(header::RANGE);
        request.headers_mut().remove(header::IF_MODIFIED_SINCE);
        request.headers_mut().remove(header::IF_UNMODIFIED_SINCE);
    }
    let mut files = assets.files.append_index_html_on_directories(docs);
    let result = if doc_page {
        files
            .not_found_service(if wiki {
                assets.wiki_not_found
            } else {
                assets.docs_not_found
            })
            .try_call(request)
            .await
    } else {
        files.try_call(request).await
    };
    match result {
        Ok(response) if wiki_html && response.status() == StatusCode::OK => {
            wiki_response(response.into_response(), &assets.origin, head).await
        }
        Ok(response) if wiki_html && head => response.map(|_| Body::empty()),
        Ok(response) => response.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn wiki_response(response: Response, origin: &str, head: bool) -> Response {
    let Ok(bytes) = axum::body::to_bytes(response.into_body(), 8 * 1024 * 1024).await else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let Ok(template) = std::str::from_utf8(&bytes) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let html = super::home_seo::with_origin(template, origin);
    public_response(head, "text/html; charset=utf-8", html)
}

fn public_response(head: bool, content_type: &'static str, body: String) -> Response {
    let length = body.len();
    let mut response = (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        if head { String::new() } else { body },
    )
        .into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_LENGTH, length.into());
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::{Method, Request, StatusCode, header},
    };
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    use tower::ServiceExt;

    const INDEX: &str = "<!doctype html><html><body>Orbit UI<script id=\"orbit-bootstrap\" type=\"application/json\"></script></body></html>";

    #[tokio::test]
    async fn discovery_files_never_authenticate_and_only_list_public_entry_points() {
        let assets = Assets::new();
        let app = router_with(
            assets.0.to_string_lossy().into_owned(),
            "https://community.example".into(),
            Arc::new(|_, _| panic!("discovery must not initialize sessions")),
        );
        for (path, content_type) in [
            ("/robots.txt", "text/plain; charset=utf-8"),
            ("/llms.txt", "text/plain; charset=utf-8"),
            ("/sitemap.xml", "application/xml; charset=utf-8"),
        ] {
            for method in [Method::GET, Method::HEAD] {
                let response = app
                    .clone()
                    .oneshot(
                        Request::builder()
                            .method(method.clone())
                            .uri(path)
                            .header("host", "attacker.example")
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                assert_eq!(response.status(), StatusCode::OK);
                assert_eq!(response.headers()[header::CONTENT_TYPE], content_type);
                assert_eq!(
                    response.headers()[header::CACHE_CONTROL],
                    "public, max-age=300"
                );
                assert!(response.headers().get(header::SET_COOKIE).is_none());
                let body =
                    String::from_utf8(to_bytes(response.into_body(), 8192).await.unwrap().to_vec())
                        .unwrap();
                if method == Method::HEAD {
                    assert!(body.is_empty());
                    continue;
                }
                assert!(body.contains("https://community.example/"));
                assert!(!body.contains("attacker.example"));
                assert!(!body.contains("/login"));
                assert!(!body.contains("/u/"));
                if path == "/robots.txt" {
                    assert!(body.contains("Allow: /"));
                    assert!(body.contains("Sitemap: https://community.example/sitemap.xml"));
                } else if path == "/llms.txt" {
                    assert!(body.contains("(https://community.example/docs/llms.txt)"));
                } else {
                    assert_eq!(body.matches("<loc>").count(), 2);
                    assert!(body.contains("<loc>https://community.example/wiki/</loc>"));
                }
            }
        }
    }

    #[tokio::test]
    async fn only_anonymous_home_requests_use_the_lightweight_entry() {
        use orbit_application::{
            AccountId, AuthenticatedSession, BootstrapError, BootstrapGame, BootstrapResult,
        };
        let assets = Assets::new();
        std::fs::write(
            assets.0.join("homepage.html"),
            format!("<title>Orbit Imperium</title>LIGHTWEIGHT SIGNUP_LINK{INDEX}"),
        )
        .unwrap();
        std::fs::write(
            assets.0.join("homepage-closed.html"),
            format!("<title>Orbit Imperium</title>CLOSED{INDEX}"),
        )
        .unwrap();
        for signup_enabled in [true, false] {
            for result in [
                BootstrapResult::Anonymous,
                BootstrapResult::Unavailable {
                    code: BootstrapError::Unavailable,
                },
                BootstrapResult::Authenticated {
                    authentication: None,
                    session: AuthenticatedSession {
                        account: AccountId(uuid::Uuid::nil()),
                        csrf: "csrf".into(),
                        expires_at: 0,
                        memberships: vec![],
                    },
                    game: BootstrapGame::NoMembership,
                },
            ] {
                let anonymous = matches!(result, BootstrapResult::Anonymous);
                let app = router_with(
                    assets.0.to_string_lossy().into_owned(),
                    "https://community.example".into(),
                    Arc::new(move |_, _| {
                        let result = result.clone();
                        Box::pin(async move {
                            Bootstrap {
                                version: 1,
                                signup_enabled,
                                result,
                            }
                        })
                    }),
                );
                for path in ["/", "/index.html", "/login", "/u/demo/overview"] {
                    let response = app
                        .clone()
                        .oneshot(Request::get(path).body(Body::empty()).unwrap())
                        .await
                        .unwrap();
                    assert_eq!(response.status(), StatusCode::OK);
                    let body = String::from_utf8(
                        to_bytes(response.into_body(), 16384)
                            .await
                            .unwrap()
                            .to_vec(),
                    )
                    .unwrap();
                    assert_eq!(
                        body.contains(if signup_enabled {
                            "LIGHTWEIGHT"
                        } else {
                            "CLOSED"
                        }),
                        anonymous && matches!(path, "/" | "/index.html"),
                        "{path}"
                    );
                    assert_eq!(
                        body.contains("SIGNUP_LINK"),
                        anonymous && signup_enabled && matches!(path, "/" | "/index.html")
                    );
                }
            }
        }
        for path in [
            "/homepage.html",
            "/homepage-closed.html",
            "/%68omepage-closed.html",
        ] {
            let response = assets
                .router()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::NOT_FOUND);
        }
    }

    #[tokio::test]
    async fn homepage_metadata_is_in_the_initial_response_and_not_on_app_routes() {
        let assets = Assets::new();
        std::fs::write(
            assets.0.join("index.html"),
            format!("<html><head><title>Orbit Imperium</title></head><body>{INDEX}</body></html>"),
        )
        .unwrap();
        for path in [
            "/",
            "/?utm_source=example",
            "/index.html",
            "/login",
            "/signup",
            "/u/demo/overview",
            "/unknown",
        ] {
            let response = assets
                .router()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            let home = path == "/" || path.starts_with("/?") || path == "/index.html";
            assert_eq!(
                response.headers().get("x-robots-tag").is_some(),
                !home,
                "{path}"
            );
            let body = String::from_utf8(
                to_bytes(response.into_body(), 16384)
                    .await
                    .unwrap()
                    .to_vec(),
            )
            .unwrap();
            assert_eq!(body.contains("rel=\"canonical\""), home, "{path}");
            assert_eq!(body.contains("application/ld+json"), home, "{path}");
            assert_eq!(body.matches("<title").count(), 1, "{path}");
            if home {
                assert!(body.contains("href=\"https://community.example/\""));
                assert!(!body.contains("utm_source"));
                assert!(body.contains("property=\"og:image\""));
            }
        }
    }

    #[tokio::test]
    async fn public_documents_never_bootstrap_a_session_and_discourage_indexing() {
        let assets = Assets::new();
        let app = router_with(
            assets.0.to_string_lossy().into_owned(),
            "https://community.example".into(),
            Arc::new(|_, _| panic!("public document must not initialize the reader's game")),
        );
        for path in [
            "/reports/shared/00000000-0000-4000-8000-000000000001",
            "/profile",
            "/profiles/00000000-0000-4000-8000-000000000001",
            "/profiles/empire/00000000-0000-4000-8000-000000000001",
            "/commemorations/00000000-0000-4000-8000-000000000001",
            "/alliances/00000000-0000-4000-8000-000000000001/00000000-0000-4000-8000-000000000002",
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::get(path)
                        .header(header::COOKIE, "orbit_session=private")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(
                response.headers()["x-robots-tag"],
                "noindex, nofollow, noarchive"
            );
            assert_eq!(response.headers()["referrer-policy"], "no-referrer");
            assert_eq!(
                response.headers()[header::CACHE_CONTROL],
                "private, no-store"
            );
            let body = String::from_utf8(
                to_bytes(response.into_body(), 65536)
                    .await
                    .unwrap()
                    .to_vec(),
            )
            .unwrap();
            assert!(body.contains("anonymous"));
            assert!(!body.contains("private"));
        }
    }

    fn guest() -> Bootstrap {
        Bootstrap {
            version: 1,
            signup_enabled: false,
            result: orbit_application::BootstrapResult::Anonymous,
        }
    }
    struct Assets(PathBuf);

    impl Assets {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let root = std::env::temp_dir().join(format!(
                "orbit-http-assets-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(root.join("assets")).unwrap();
            std::fs::write(root.join("index.html"), INDEX).unwrap();
            std::fs::write(root.join("assets/app.js"), "console.log('orbit');").unwrap();
            std::fs::write(root.join("assets/app.css"), "body { color: white; }").unwrap();
            std::fs::write(root.join("LICENSE.txt"), "project license").unwrap();
            std::fs::write(root.join("third-party.txt"), "dependency notices").unwrap();
            Self(root)
        }

        fn router(&self) -> Router {
            router_with(
                self.0.to_str().unwrap().to_owned(),
                "https://community.example".into(),
                Arc::new(|_, _| Box::pin(async { guest() })),
            )
        }
    }

    impl Drop for Assets {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[tokio::test]
    async fn browser_history_paths_serve_uncached_entry_document() {
        let assets = Assets::new();
        for path in [
            "/",
            "/index.html",
            "/login",
            "/u/00000000-0000-0000-0000-000000000001/b/earth/overview?tab=details",
            "/u/00000000-0000-0000-0000-000000000001/unknown",
            "/unknown-ui-path",
        ] {
            let response = assets
                .router()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK, "{path}");
            assert_eq!(
                response.headers()[header::CONTENT_TYPE],
                "text/html",
                "{path}"
            );
            assert_eq!(
                response
                    .headers()
                    .get(header::CACHE_CONTROL)
                    .and_then(|h| h.to_str().ok()),
                Some("private, no-store"),
                "{path}"
            );
            assert_eq!(
                to_bytes(response.into_body(), 1024).await.unwrap(),
                crate::bootstrap_html::render_bootstrap_html(INDEX, &guest()).unwrap(),
                "{path}"
            );
        }
    }

    #[tokio::test]
    async fn head_deep_link_has_document_headers_without_body() {
        let assets = Assets::new();
        let response = assets
            .router()
            .oneshot(
                Request::head("/u/demo/b/earth/overview?tab=details")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "text/html");
        assert_eq!(
            response.headers()[header::CACHE_CONTROL],
            "private, no-store"
        );
        assert_ne!(
            response
                .headers()
                .get(header::CONTENT_LENGTH)
                .and_then(|h| h.to_str().ok()),
            Some(INDEX.len().to_string().as_str())
        );
        assert!(
            to_bytes(response.into_body(), 1024)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn missing_resources_and_server_routes_never_become_html() {
        let assets = Assets::new();
        for path in [
            "/api",
            "/api/unknown",
            "/v1",
            "/v1/unknown",
            "/%761/unknown",
            "/%61pi/v3/unknown",
            "/health",
            "/health/unknown",
            "/docs/missing-page",
            "/%64ocs/missing-page",
            "/docs/missing-page/",
            "/docs/missing-page.md",
            "/assets/missing.js",
            "/assets/missing.css",
            "/assets/missing",
            "/favicon.ico",
            "/missing.json",
            "/homepage.html",
            "/homepage-closed.html",
            "/%68omepage-closed.html",
            "/nested/missing.js",
            "/missing.js/",
            "/missing%2Ejs",
            "/%61ssets/missing",
        ] {
            for method in [Method::GET, Method::HEAD] {
                let response = assets
                    .router()
                    .oneshot(
                        Request::builder()
                            .method(method.clone())
                            .uri(path)
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                assert_eq!(response.status(), StatusCode::NOT_FOUND, "{method} {path}");
                assert_ne!(
                    response
                        .headers()
                        .get(header::CONTENT_TYPE)
                        .and_then(|h| h.to_str().ok()),
                    Some("text/html"),
                    "{method} {path}"
                );
            }
        }
    }

    #[tokio::test]
    async fn non_read_methods_do_not_receive_entry_document() {
        let assets = Assets::new();
        for method in [
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ] {
            for path in [
                "/login",
                "/u/demo/overview",
                "/robots.txt",
                "/docs/",
                "/docs/guide",
                "/llms.txt",
                "/sitemap.xml",
                "/",
                "/index.html",
                "/assets/app.js",
            ] {
                let response = assets
                    .router()
                    .oneshot(
                        Request::builder()
                            .method(method.clone())
                            .uri(path)
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                assert_eq!(
                    response.status(),
                    StatusCode::METHOD_NOT_ALLOWED,
                    "{method} {path}"
                );
                assert_ne!(
                    response
                        .headers()
                        .get(header::CONTENT_TYPE)
                        .and_then(|h| h.to_str().ok()),
                    Some("text/html")
                );
            }
        }
    }

    #[tokio::test]
    async fn wiki_serves_the_configured_origin_in_html_and_sitemap() {
        let assets = Assets::new();
        let wiki = assets.0.join("wiki");
        std::fs::create_dir_all(wiki.join("ships/compare")).unwrap();
        std::fs::write(wiki.join("pages.txt"), "/wiki/\n/wiki/ships/compare/\n").unwrap();
        std::fs::write(wiki.join("ships/compare/index.html"),
            r#"<link rel="canonical" href="__ORBIT_ORIGIN__/wiki/ships/compare/"><script type="application/ld+json">{"url":"__ORBIT_ORIGIN_JSON__/wiki/ships/compare/"}</script>"#).unwrap();
        let app = router_with(
            assets.0.to_string_lossy().into_owned(),
            "https://community.example:8443".into(),
            Arc::new(|_, _| panic!("public wiki must not bootstrap")),
        );
        for url in [
            "/wiki/ships/compare/?units=Recycler,LargeCargo",
            "/wiki/ships/compare/index.html",
            "/sitemap.xml",
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::get(url)
                        .header("host", "attacker.example")
                        .header("range", "bytes=0-16")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let body =
                String::from_utf8(to_bytes(response.into_body(), 8192).await.unwrap().to_vec())
                    .unwrap();
            let head = app
                .clone()
                .oneshot(Request::head(url).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(
                head.headers()[header::CONTENT_LENGTH],
                body.len().to_string()
            );
            assert!(to_bytes(head.into_body(), 8192).await.unwrap().is_empty());
            assert!(!body.contains("__ORBIT_ORIGIN"));
            assert!(!body.contains("attacker.example"));
            assert!(!body.contains("units="));
            if url == "/sitemap.xml" {
                assert_eq!(body.matches("<loc>").count(), 3);
                assert!(
                    body.contains("<loc>https://community.example:8443/wiki/ships/compare/</loc>")
                );
            } else {
                assert_eq!(
                    body.matches("https://community.example:8443/wiki/ships/compare/")
                        .count(),
                    2
                );
            }
        }
    }

    #[tokio::test]
    async fn wiki_articles_and_search_never_fall_back_to_game_or_api_docs() {
        let assets = Assets::new();
        let wiki = assets.0.join("wiki");
        std::fs::create_dir_all(wiki.join("ships/recycler")).unwrap();
        std::fs::create_dir(wiki.join("pagefind")).unwrap();
        std::fs::write(wiki.join("ships/recycler/index.html"), "Recycler").unwrap();
        std::fs::write(wiki.join("pagefind/pagefind.js"), "search").unwrap();
        std::fs::write(wiki.join("404.html"), "Browse wiki").unwrap();
        let app = router_with(
            assets.0.to_string_lossy().into_owned(),
            "https://example.org".into(),
            Arc::new(|_, _| panic!("wiki must not bootstrap")),
        );
        for (path, status, expected) in [
            ("/wiki/ships/recycler/", StatusCode::OK, "Recycler"),
            ("/wiki/pagefind/pagefind.js", StatusCode::OK, "search"),
            ("/wiki/unknown/", StatusCode::NOT_FOUND, "Browse wiki"),
            ("/wiki/pagefind/missing.js", StatusCode::NOT_FOUND, ""),
        ] {
            let response = app
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), status);
            assert_eq!(
                to_bytes(response.into_body(), 8192).await.unwrap(),
                expected
            );
        }
    }

    #[tokio::test]
    async fn docs_serve_static_html_and_markdown_without_bootstrapping_the_game() {
        let assets = Assets::new();
        let docs = assets.0.join("docs");
        std::fs::create_dir_all(docs.join("guides/reports")).unwrap();
        std::fs::write(docs.join("index.html"), "Docs home").unwrap();
        std::fs::write(docs.join("guides/reports/index.html"), "Report guide").unwrap();
        std::fs::write(docs.join("guides/reports.md"), "# Report guide").unwrap();
        let app = router_with(
            assets.0.to_string_lossy().into_owned(),
            "https://community.example".into(),
            Arc::new(|_, _| panic!("reading the docs must not initialize a game")),
        );
        for (path, mime, content) in [
            ("/docs/", "text/html", "Docs home"),
            ("/docs/guides/reports/", "text/html", "Report guide"),
            ("/docs/guides/reports.md", "text/markdown", "# Report guide"),
        ] {
            for method in [Method::GET, Method::HEAD] {
                let response = app
                    .clone()
                    .oneshot(
                        Request::builder()
                            .method(method.clone())
                            .uri(path)
                            .header(header::COOKIE, "orbit_session=private")
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                assert_eq!(response.status(), StatusCode::OK, "{path}");
                assert_eq!(response.headers()[header::CONTENT_TYPE], mime);
                assert_eq!(
                    to_bytes(response.into_body(), 1024).await.unwrap(),
                    if method == Method::HEAD { "" } else { content }
                );
            }
        }
        for (path, canonical) in [
            ("/docs", "/docs/"),
            (
                "/docs/guides/reports?lang=en",
                "/docs/guides/reports/?lang=en",
            ),
        ] {
            let response = app
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT);
            assert_eq!(response.headers()[header::LOCATION], canonical);
        }
    }

    #[tokio::test]
    async fn missing_doc_pages_offer_navigation_while_missing_assets_return_empty_404s() {
        let assets = Assets::new();
        std::fs::create_dir(assets.0.join("docs")).unwrap();
        std::fs::write(assets.0.join("docs/404.html"), "Browse API documentation").unwrap();
        for (path, html) in [
            ("/docs/old-guide", true),
            ("/docs/missing.md", false),
            ("/docs/_astro/missing.js", false),
            ("/docs/api/missing", false),
        ] {
            for method in [Method::GET, Method::HEAD] {
                let response = assets
                    .router()
                    .oneshot(
                        Request::builder()
                            .method(method.clone())
                            .uri(path)
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
                assert_eq!(
                    response
                        .headers()
                        .get(header::CONTENT_TYPE)
                        .is_some_and(|v| v == "text/html"),
                    html
                );
                assert_eq!(
                    to_bytes(response.into_body(), 1024).await.unwrap(),
                    if html && method == Method::GET {
                        "Browse API documentation"
                    } else {
                        ""
                    }
                );
            }
        }
    }

    #[tokio::test]
    async fn existing_static_files_keep_their_content_and_type() {
        let assets = Assets::new();
        for (path, content, content_type) in [
            ("/assets/app.js", "console.log('orbit');", "text/javascript"),
            ("/assets/app.css", "body { color: white; }", "text/css"),
            ("/LICENSE.txt", "project license", "text/plain"),
            ("/third-party.txt", "dependency notices", "text/plain"),
        ] {
            let response = assets
                .router()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(response.headers()[header::CONTENT_TYPE], content_type);
            assert_eq!(to_bytes(response.into_body(), 1024).await.unwrap(), content);
        }
    }
    #[tokio::test]
    async fn conditional_and_range_document_requests_are_complete_private_responses() {
        let assets = Assets::new();
        for name in ["range", "if-none-match", "if-modified-since"] {
            let response = assets
                .router()
                .oneshot(
                    Request::get("/")
                        .header(
                            name,
                            match name {
                                "range" => "bytes=0-5",
                                "if-none-match" => "*",
                                _ => "Wed, 21 Oct 2099 07:28:00 GMT",
                            },
                        )
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert_eq!(
                response.headers()[header::CACHE_CONTROL],
                "private, no-store"
            );
            assert_eq!(response.headers()[header::VARY], "Cookie");
            assert!(response.headers().get(header::ETAG).is_none());
            assert!(response.headers().get(header::LAST_MODIFIED).is_none());
            let body = to_bytes(response.into_body(), 4096).await.unwrap();
            assert!(String::from_utf8_lossy(&body).contains("anonymous"));
        }
    }
    #[tokio::test]
    async fn assets_and_head_do_not_prepare_private_data() {
        let assets = Assets::new();
        let app = router_with(
            assets.0.to_string_lossy().into_owned(),
            "https://community.example".into(),
            Arc::new(|_, _| panic!("must not authenticate")),
        );
        for (method, path) in [
            (Method::GET, "/assets/app.js"),
            (Method::HEAD, "/"),
            (Method::HEAD, "/assets/app.css"),
            (Method::GET, "/LICENSE.txt"),
            (Method::GET, "/third-party.txt"),
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(path)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
        }
    }
    #[tokio::test]
    async fn extensionless_static_files_are_not_replaced_with_game_html() {
        let assets = Assets::new();
        std::fs::write(assets.0.join("manifest"), "asset bytes").unwrap();
        let app = router_with(
            assets.0.to_string_lossy().into_owned(),
            "https://community.example".into(),
            Arc::new(|_, _| panic!("asset must not authenticate")),
        );
        let response = app
            .oneshot(Request::get("/manifest").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            to_bytes(response.into_body(), 1024).await.unwrap(),
            "asset bytes"
        );
    }
}
