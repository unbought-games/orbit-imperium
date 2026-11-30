//! One boundary for app code redemption, authenticated identity and revocation.
use super::*;
use axum::{Router, response::Response};
use http_body_util::BodyExt;
use orbit_application::{NativeHandoff, token_digest};
use orbit_transport_http::{
    HttpConfig, router_with_auth,
    test_http::{Body, Request},
};
use serde_json::{Value, json};
use tower::ServiceExt;

const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

async fn pending(store: &PgStore, tokens: &unbought_auth::Tokens) -> String {
    let code = unbought_auth::random_secret();
    store
        .complete_native_login(
            tokens.clone(),
            NativeHandoff {
                code_digest: &token_digest(&code),
                challenge: CHALLENGE,
            },
            None,
        )
        .await
        .unwrap();
    code
}

async fn exchange(app: &Router, code: &str, verifier: &str) -> Response {
    app.clone()
        .oneshot(
            Request::post("/v1/auth/native/exchange")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({"code":code,"code_verifier":verifier}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap()
}

async fn token(response: Response) -> String {
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert!(!response.headers().contains_key("set-cookie"));
    let json: Value =
        serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(json["token_type"], "Bearer");
    json["access_token"].as_str().unwrap().to_owned()
}

async fn call(app: &Router, method: &str, path: &str, bearer: &str) -> Response {
    app.clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(path)
                .header("authorization", format!("Bearer {bearer}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn native_player_session_enforces_pkce_player_rights_and_revocation() {
    let url = std::env::var("TEST_DATABASE_URL").expect("use make test-db");
    let store = PgStore::connect(&url)
        .await
        .unwrap()
        .with_native_session_idle_seconds(600);
    store.migrate().await.unwrap();
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let mut owner = refresh_fixture();
    owner.validated_at = unbought_auth::now();
    let mut other = refresh_fixture();
    other.validated_at = unbought_auth::now();
    let web_cookie = "9".repeat(64);
    let web = store
        .complete_oidc_login(owner.clone(), &token_digest(&web_cookie), "csrf", None)
        .await
        .unwrap();
    let (_guard, drain) = tokio::sync::watch::channel(false);
    let app = router_with_auth(
        store.clone(),
        HttpConfig {
            account_url: None,
            origin: "https://orbit.example.test".into(),
            assets: "missing".into(),
            login_per_minute: 30,
            signup: None,
            signup_per_minute: 5,
            legacy_signup_enabled: false,
            wake: None,
            observer: None,
        },
        drain,
        Some(
            unbought_auth::RelyingParty::new(unbought_auth::Configuration {
                issuer: owner.identity.issuer.clone(),
                client_id: owner.client_id.clone(),
                client_secret: "unused-fixture".into(),
                redirect_uri: "https://orbit.example.test/v1/auth/callback".into(),
            })
            .unwrap(),
        ),
    );
    let code = pending(&store, &owner).await;
    assert_eq!(exchange(&app, &code, &"x".repeat(43)).await.status(), 401);
    let (first, second) = tokio::join!(
        exchange(&app, &code, VERIFIER),
        exchange(&app, &code, VERIFIER)
    );
    let (success, denied) = if first.status().is_success() {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(denied.status(), 401);
    let bearer = token(success).await;
    let binding = format!(
        "/v1/universes/{}/binding?request_id={}",
        Uuid::new_v4(),
        Uuid::new_v4()
    );
    assert_eq!(call(&app, "GET", &binding, &bearer).await.status(), 404);
    let session = call(&app, "GET", "/v1/session", &bearer).await;
    assert_eq!(session.status(), 200);
    let session: Value =
        serde_json::from_slice(&session.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(session["account"], web.account.0.to_string());
    assert_eq!(session["memberships"], json!([]));
    let remaining = session["expires_at"].as_i64().unwrap() - unbought_auth::now() * 1000;
    assert!((590_000..=601_000).contains(&remaining));
    let sibling = token(exchange(&app, &pending(&store, &owner).await, VERIFIER).await).await;
    assert_eq!(
        call(&app, "POST", "/v1/auth/native/logout", &bearer)
            .await
            .status(),
        204
    );
    assert_eq!(
        call(&app, "GET", "/v1/session", &bearer).await.status(),
        401
    );

    assert_eq!(
        call(&app, "GET", "/v1/session", &sibling).await.status(),
        200
    );
    let expired = pending(&store, &owner).await;
    sqlx::query("UPDATE sessions SET expires_at=0 WHERE digest=(SELECT digest FROM native_player_sessions WHERE code_digest=$1)")
        .bind(token_digest(&expired)).execute(&pool).await.unwrap();
    assert_eq!(exchange(&app, &expired, VERIFIER).await.status(), 401);

    let mut devices = Vec::new();
    for _ in 0..3 {
        let code = pending(&store, &owner).await;
        devices.push(token(exchange(&app, &code, VERIFIER).await).await);
    }
    let unrelated = token(exchange(&app, &pending(&store, &other).await, VERIFIER).await).await;
    sqlx::query("UPDATE sessions SET expires_at=0 WHERE digest=(SELECT digest FROM native_player_sessions WHERE bearer_digest=$1)")
        .bind(token_digest(&devices[2])).execute(&pool).await.unwrap();
    for path in ["/v1/session/renew", "/v1/auth/native/logout-all"] {
        assert_eq!(call(&app, "POST", path, &devices[2]).await.status(), 401);
    }
    assert_eq!(
        call(&app, "GET", "/v1/session", &devices[2]).await.status(),
        401
    );
    let pending_at_logout = pending(&store, &owner).await;
    assert_eq!(
        call(&app, "POST", "/v1/auth/native/logout-all", &devices[0])
            .await
            .status(),
        204
    );
    for bearer in &devices {
        assert_eq!(call(&app, "GET", "/v1/session", bearer).await.status(), 401);
    }
    assert_eq!(
        exchange(&app, &pending_at_logout, VERIFIER).await.status(),
        401
    );
    assert_eq!(
        call(&app, "GET", "/v1/session", &unrelated).await.status(),
        200
    );
    assert!(
        store
            .lookup_session(&token_digest(&web_cookie))
            .await
            .unwrap()
            .is_some()
    );
    let central_logout = serde_json::from_value(json!({
        "iss": other.identity.issuer, "aud":other.client_id, "sid":other.identity.session_id,
        "sub":other.identity.subject, "jti":Uuid::new_v4(), "iat":unbought_auth::now(),
        "exp":unbought_auth::now()+60, "events":{"http://schemas.openid.net/event/backchannel-logout":{}}
    })).unwrap();
    store
        .revoke_oidc(&other.identity.issuer, &other.client_id, central_logout)
        .await
        .unwrap();
    assert_eq!(
        call(&app, "GET", "/v1/session", &unrelated).await.status(),
        401
    );
}
