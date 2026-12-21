//! Sends resolved pixel data. There are no provider-side fetches of Orbit URLs.
use super::{ArtError, ImageInput, pixels};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

pub(super) const RESPONSE_LIMIT: usize = 16 * 1024 * 1024;
const IMAGE_API: &str = "https://api.openai.com/v1/images";

pub(super) struct ImageClient {
    pub(super) http: reqwest::Client,
    base: String,
    pub(super) test_provider: bool,
}

#[derive(Deserialize)]
struct ImageResponse {
    data: Vec<ImageData>,
    #[serde(default)]
    usage: serde_json::Value,
}
#[derive(Deserialize)]
struct ImageData {
    b64_json: String,
}

impl ImageClient {
    pub fn configured() -> Result<Self, ArtError> {
        #[cfg(feature = "test-support")]
        if let Ok(base) = std::env::var("ORBIT_PRESS_TEST_IMAGES_BASE_URL") {
            return Self::local(&base);
        }
        Self::new(IMAGE_API.into(), false)
    }
    #[cfg(any(feature = "test-support", test))]
    pub(super) fn local(base: &str) -> Result<Self, ArtError> {
        let url = reqwest::Url::parse(base).map_err(|_| ArtError("press_art_test_endpoint"))?;
        if url.scheme() != "http"
            || !matches!(url.host_str(), Some("127.0.0.1" | "[::1]"))
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err(ArtError("press_art_test_endpoint"));
        }
        Self::new(url.as_str().trim_end_matches('/').to_owned(), true)
    }
    fn new(base: String, test_provider: bool) -> Result<Self, ArtError> {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(240))
            .build()
            .map_err(|_| ArtError("press_art_http_client"))?;
        Ok(Self {
            http,
            base,
            test_provider,
        })
    }
    pub async fn illustrate(
        &self,
        key: &str,
        model: &str,
        prompt: &str,
        inputs: &[ImageInput],
    ) -> Result<(Vec<u8>, serde_json::Value), ArtError> {
        let mut payload = json!({"model":model,"prompt":prompt,"n":1,"size":"1536x1024","quality":"medium","output_format":"webp","output_compression":85});
        let operation = if inputs.is_empty() {
            "generations"
        } else {
            payload["images"]=json!(inputs.iter().map(|input|json!({"image_url":format!("data:image/png;base64,{}",STANDARD.encode(&input.png))})).collect::<Vec<_>>());
            "edits"
        };
        let credential = if self.test_provider {
            "local-press-test"
        } else {
            key
        };
        let mut response = self
            .http
            .post(format!("{}/{operation}", self.base))
            .bearer_auth(credential)
            .json(&payload)
            .send()
            .await
            .map_err(|e| {
                ArtError(if e.is_timeout() {
                    "press_art_provider_timeout"
                } else if e.is_connect() {
                    "press_art_provider_connection"
                } else {
                    "press_art_provider_transport"
                })
            })?;
        let status = response.status();
        if !status.is_success() {
            return Err(provider_failure(response, operation).await);
        }
        if response
            .content_length()
            .is_some_and(|len| len > RESPONSE_LIMIT as u64)
        {
            return Err(ArtError("press_art_provider_response_size"));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| ArtError("press_art_provider_incomplete"))?
        {
            if bytes.len() + chunk.len() > RESPONSE_LIMIT {
                return Err(ArtError("press_art_provider_response_size"));
            }
            bytes.extend_from_slice(&chunk);
        }
        tokio::task::spawn_blocking(move || {
            let output: ImageResponse = serde_json::from_slice(&bytes)
                .map_err(|_| ArtError("press_art_provider_response_format"))?;
            let [image] = output.data.as_slice() else {
                return Err(ArtError("press_art_provider_image_count"));
            };
            let decoded = STANDARD
                .decode(&image.b64_json)
                .map_err(|_| ArtError("press_art_provider_base64"))?;
            Ok((pixels::publication_webp(&decoded)?, output.usage))
        })
        .await
        .map_err(|_| ArtError("press_art_image_task"))?
    }
}

// Providers can echo prompts, file contents or request data in messages. Retain
// only the HTTP status, provider request ID and a closed vocabulary of codes.
pub(super) async fn provider_failure(mut response: reqwest::Response, operation: &str) -> ArtError {
    let status = response.status();
    let request_id = response
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .filter(|v| {
            v.len() <= 96
                && v.starts_with("req_")
                && v.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        })
        .unwrap_or("unavailable")
        .to_owned();
    let mut body = Vec::new();
    while let Ok(Some(chunk)) = response.chunk().await {
        if body.len() + chunk.len() > 8192 {
            body.clear();
            break;
        }
        body.extend_from_slice(&chunk);
    }
    let detail = serde_json::from_slice::<serde_json::Value>(&body).unwrap_or_default();
    let code = match detail["error"]["code"].as_str() {
        Some("insufficient_quota" | "credit_balance_exhausted" | "billing_hard_limit_reached") => {
            "press_art_provider_quota"
        }
        Some("model_not_found") => "press_art_provider_model",
        Some("moderation_blocked" | "content_policy_violation") => "press_art_provider_moderation",
        Some("invalid_image" | "invalid_image_format" | "image_parse_error") => {
            "press_art_provider_invalid_reference"
        }
        _ => match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => "press_art_provider_credentials",
            StatusCode::TOO_MANY_REQUESTS => "press_art_provider_rate_limited",
            s if s.is_server_error() => "press_art_provider_unavailable",
            _ => "press_art_provider_rejected",
        },
    };
    let parameter = detail["error"]["param"]
        .as_str()
        .filter(|s| {
            matches!(
                *s,
                "model"
                    | "prompt"
                    | "size"
                    | "quality"
                    | "images"
                    | "output_format"
                    | "output_compression"
                    | "n"
            )
        })
        .unwrap_or("unspecified");
    tracing::warn!(event="press_art_provider_request_failed",operation,http_status=status.as_u16(),provider_request_id=%request_id,parameter,code);
    ArtError(code)
}
#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, extract::State, http::HeaderMap, routing::post};
    use std::{io::Cursor, sync::Arc};

    #[test]
    fn test_transport_never_accepts_remote_or_redirected_credentials() {
        for base in [
            "https://api.openai.com/v1/images",
            "http://localhost.example/v1/images",
            "http://u:p@127.0.0.1/v1/images",
            "http://127.0.0.1/v1/images?key=secret",
        ] {
            assert!(ImageClient::local(base).is_err());
        }
    }

    #[tokio::test]
    async fn provider_quota_has_a_searchable_diagnostic_without_returning_provider_text() {
        let error = || async {
            (
                StatusCode::TOO_MANY_REQUESTS,
                Json(
                    json!({"error":{"code":"credit_balance_exhausted","message":"private source material"}}),
                ),
            )
        };
        let router = Router::new().route("/images/generations", post(error));
        let socket = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let client =
            ImageClient::local(&format!("http://{}/images", socket.local_addr().unwrap())).unwrap();
        let server = tokio::spawn(async move { axum::serve(socket, router).await.unwrap() });
        let err = client
            .illustrate("unused", "fixture", "A planet", &[])
            .await
            .unwrap_err();
        assert_eq!(err.0, "press_art_provider_quota");
        server.abort();
    }

    #[tokio::test]
    async fn references_reach_edits_as_image_bytes_and_unillustrated_stories_use_generations() {
        let scene = image::RgbImage::from_pixel(1536, 1024, image::Rgb([21, 34, 55]));
        let mut png = Cursor::new(Vec::new());
        scene.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let returned = Arc::new(STANDARD.encode(png.into_inner()));
        async fn fake(
            State(returned): State<Arc<String>>,
            headers: HeaderMap,
            uri: axum::http::Uri,
            Json(body): Json<serde_json::Value>,
        ) -> Json<serde_json::Value> {
            assert_eq!(headers["authorization"], "Bearer local-press-test");
            assert_eq!(body["size"], "1536x1024");
            assert_eq!(body["output_format"], "webp");
            if uri.path().ends_with("/edits") {
                let images = body["images"].as_array().unwrap();
                assert_eq!(images.len(), 2);
                for (index, (name, color)) in [
                    ("Recycler hull", [191, 46, 90]),
                    ("Pilot's emblem", [32, 171, 64]),
                ]
                .iter()
                .enumerate()
                {
                    assert!(
                        body["prompt"]
                            .as_str()
                            .unwrap()
                            .contains(&format!("Image {}: {name}", index + 1))
                    );
                    let url = images[index]["image_url"]
                        .as_str()
                        .unwrap()
                        .strip_prefix("data:image/png;base64,")
                        .unwrap();
                    let reference = image::load_from_memory(&STANDARD.decode(url).unwrap())
                        .unwrap()
                        .to_rgb8();
                    assert_eq!(reference.dimensions(), (2, 1));
                    assert_eq!(&reference.get_pixel(0, 0).0, color);
                }
                assert!(body["prompt"].as_str().unwrap().contains("Three recyclers"));
            } else {
                assert_eq!(uri.path(), "/v1/images/generations");
                assert!(body.get("images").is_none());
            }
            Json(json!({"data":[{"b64_json":returned.as_str()}]}))
        }
        let router = Router::new()
            .route("/v1/images/edits", post(fake))
            .route("/v1/images/generations", post(fake))
            .with_state(returned);
        let socket = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let client = ImageClient::local(&format!(
            "http://{}/v1/images",
            socket.local_addr().unwrap()
        ))
        .unwrap();
        let server = tokio::spawn(async move { axum::serve(socket, router).await.unwrap() });
        let sources = [
            ("Recycler hull", [191, 46, 90]),
            ("Pilot's emblem", [32, 171, 64]),
        ]
        .map(|(label, color)| {
            let mut bytes = Cursor::new(Vec::new());
            image::RgbImage::from_pixel(2, 1, image::Rgb(color))
                .write_to(&mut bytes, image::ImageFormat::Png)
                .unwrap();
            ImageInput {
                label: label.into(),
                provenance: "Public art".into(),
                png: bytes.into_inner(),
            }
        });
        let brief = super::super::PressArtBrief {
            byline: "Vera Wake".into(),
            desk: "salvage".into(),
            persona: "Wry salvage correspondent".into(),
            headline: "The salvage crews arrive".into(),
            section: "Salvage".into(),
            dek: String::new(),
            body: "Pilots watched the field disappear.".into(),
            references: vec![],
            evidence: vec![orbit_storage_postgres::press_art_evidence::PressArtFact {
                source: "Shared report".into(),
                observed_at: 0,
                detail: "Three recyclers".into(),
            }],
        };
        for inputs in [&sources[..], &[]] {
            let prompt = super::super::art_direction(&brief, inputs);
            let result = client
                .illustrate(
                    "private-test-secret",
                    "fixture-image-model",
                    &prompt,
                    inputs,
                )
                .await
                .unwrap();
            assert_eq!(
                image::guess_format(&result.0).unwrap(),
                image::ImageFormat::WebP
            );
        }
        server.abort();
    }
}
