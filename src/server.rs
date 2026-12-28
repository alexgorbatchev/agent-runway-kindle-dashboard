use crate::{auth::TokenVerifier, model::Dashboard, render::Renderer, svg};
use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::{Query, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use chrono_tz::Tz;
use serde::Deserialize;
use serde_json::json;
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
};

/// Runtime settings for the Kindle PNG renderer HTTP server.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub listen: SocketAddr,
    pub runway_url: String,
    pub runway_host: Option<String>,
    pub runway_trusted_user_header: Option<String>,
    pub runway_trusted_user: Option<String>,
    pub auth: Option<TokenVerifier>,
    pub default_tz: Tz,
    pub upstream_timeout: Duration,
}

struct AppState {
    client: reqwest::Client,
    config: ServerConfig,
    renderer: Renderer,
}

#[derive(Debug, Deserialize)]
struct RenderQuery {
    tz: Option<String>,
}

/// Builds the Axum router (exposed for integration tests).
pub fn build_router(config: ServerConfig) -> Result<Router> {
    let client = reqwest::Client::builder()
        .timeout(config.upstream_timeout)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .context("failed to build HTTP client")?;
    let state = Arc::new(AppState {
        client,
        config,
        renderer: Renderer::new(),
    });
    Ok(Router::new()
        .route("/health", get(health))
        .route("/dashboard.png", get(dashboard_png))
        .route("/dashboard.svg", get(dashboard_svg))
        .fallback(not_found)
        .with_state(state))
}

/// Starts the HTTP server and runs until SIGTERM or SIGINT.
pub async fn run(config: ServerConfig) -> Result<()> {
    let listen = config.listen;
    let router = build_router(config)?;
    let listener = TcpListener::bind(listen)
        .await
        .with_context(|| format!("failed to bind {listen}"))?;
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = terminate.recv() => {},
                _ = interrupt.recv() => {},
            }
        })
        .await
        .context("HTTP server error")
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, Json(json!({ "status": "ok" })))
}

async fn not_found() -> impl IntoResponse {
    json_error(StatusCode::NOT_FOUND, "not_found", "No such endpoint.")
}

async fn dashboard_png(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<RenderQuery>,
) -> Response {
    if let Err(resp) = check_auth(&state, &headers) {
        return resp;
    }
    let tz = match resolve_tz(query.tz.as_deref(), state.config.default_tz) {
        Ok(tz) => tz,
        Err(resp) => return resp,
    };
    let dashboard = match fetch_dashboard(&state).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    let generated_at = dashboard.generated_at.clone();
    let renderer = Arc::clone(&state);
    let png_result =
        tokio::task::spawn_blocking(move || renderer.renderer.render_png(&dashboard, tz)).await;
    match png_result {
        Ok(Ok(bytes)) => {
            let mut resp = (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, HeaderValue::from_static("image/png")),
                    (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
                    (
                        header::X_CONTENT_TYPE_OPTIONS,
                        HeaderValue::from_static("nosniff"),
                    ),
                ],
                bytes,
            )
                .into_response();
            if let Ok(val) = HeaderValue::from_str(&generated_at) {
                resp.headers_mut()
                    .insert(HeaderName::from_static("x-generated-at"), val);
            }
            resp
        }
        Ok(Err(err)) => {
            eprintln!("render error: {err:#}");
            json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "render_failed",
                "Failed to render PNG.",
            )
        }
        Err(err) => {
            eprintln!("render task panicked: {err}");
            json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "render_failed",
                "Renderer worker failed.",
            )
        }
    }
}

async fn dashboard_svg(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<RenderQuery>,
) -> Response {
    if let Err(resp) = check_auth(&state, &headers) {
        return resp;
    }
    let tz = match resolve_tz(query.tz.as_deref(), state.config.default_tz) {
        Ok(tz) => tz,
        Err(resp) => return resp,
    };
    let dashboard = match fetch_dashboard(&state).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    let markup = svg::build_svg(&dashboard, tz);
    (
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("image/svg+xml; charset=utf-8"),
            ),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
        ],
        markup,
    )
        .into_response()
}

fn check_auth(state: &AppState, headers: &HeaderMap) -> Result<(), Response> {
    let Some(verifier) = &state.config.auth else {
        return Ok(());
    };
    let auth_header = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    if verifier.verify_authorization_header(auth_header) {
        Ok(())
    } else {
        Err(json_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Missing or invalid bearer token.",
        ))
    }
}

fn resolve_tz(requested: Option<&str>, default_tz: Tz) -> Result<Tz, Response> {
    match requested {
        None | Some("") => Ok(default_tz),
        Some(raw) => raw.parse::<Tz>().map_err(|_| {
            json_error(
                StatusCode::BAD_REQUEST,
                "invalid_timezone",
                "Unknown IANA timezone.",
            )
        }),
    }
}

async fn fetch_dashboard(state: &AppState) -> Result<Dashboard, Response> {
    let base = state.config.runway_url.trim_end_matches('/');
    let url = format!("{base}/dashboard.json");
    let mut req = state.client.get(&url);

    if let Some(host) = &state.config.runway_host {
        req = req.header(header::HOST, host);
    }
    if let (Some(name), Some(value)) = (
        state.config.runway_trusted_user_header.as_deref(),
        state.config.runway_trusted_user.as_deref(),
    ) {
        req = req.header(name, value);
    }

    let resp = req.send().await.map_err(|err| {
        eprintln!("upstream fetch failed: {err}");
        json_error(
            StatusCode::BAD_GATEWAY,
            "upstream_unreachable",
            "Could not reach Agent Runway.",
        )
    })?;

    if !resp.status().is_success() {
        let code = resp.status();
        eprintln!("upstream returned HTTP {code}");
        return Err(json_error(
            StatusCode::BAD_GATEWAY,
            "upstream_error",
            &format!("Agent Runway returned HTTP {code}."),
        ));
    }

    resp.json::<Dashboard>().await.map_err(|err| {
        eprintln!("upstream JSON decode failed: {err}");
        json_error(
            StatusCode::BAD_GATEWAY,
            "upstream_invalid_json",
            "Agent Runway returned invalid JSON.",
        )
    })
}

fn json_error(status: StatusCode, code: &str, message: &str) -> Response {
    (
        status,
        [
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
        ],
        Json(json!({ "error": { "code": code, "message": message } })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use sha2::{Digest, Sha256};
    use tower::ServiceExt;

    async fn spawn_mock_runway(
        status: StatusCode,
        body: String,
    ) -> (String, tokio::task::JoinHandle<()>) {
        let app = Router::new().route(
            "/dashboard.json",
            get(move |headers: HeaderMap| {
                let body = body.clone();
                async move {
                    if let Some(user) = headers.get("x-forwarded-user")
                        && user == "reject-me"
                    {
                        return (StatusCode::FORBIDDEN, "forbidden".to_owned());
                    }
                    (status, body)
                }
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        (format!("http://{addr}"), handle)
    }

    fn sample_json() -> String {
        json!({
            "generated_at": "2026-12-28T22:48:00Z",
            "providers": [
                {
                    "id": "codex",
                    "name": "Codex",
                    "plan": "promax",
                    "checked_at": "2026-12-28T22:47:00Z",
                    "state": "runs_out",
                    "headline": "Runs out in 4d 7h",
                    "detail": "Weekly limit",
                    "notice": null,
                    "sign_in_url": null,
                    "limits": [
                        {
                            "id": "codex-weekly",
                            "name": "Weekly limit",
                            "state": "runs_out",
                            "outlook": "Runs out in 4d 7h",
                            "used": "18%",
                            "pace": {
                                "label": "4% ahead of pace",
                                "used_percent": 18.0,
                                "even_percent": 13.5,
                                "refill": "+18% in 6d 1h"
                            },
                            "burn_rate": "0.8%/h",
                            "sustainable_rate": "0.6%/h",
                            "unused_at_reset": null,
                            "runs_out_at": "2027-01-02T06:17:00Z",
                            "resets_at": "2027-01-04T00:03:00Z",
                            "chart": {
                                "starts_at": 1_798_416_203,
                                "resets_at": 1_799_021_003,
                                "points": [[1_798_417_087, 0.0], [1_798_498_000, 18.0]],
                                "projection": [1_798_870_620, 100.0]
                            }
                        }
                    ]
                }
            ]
        })
        .to_string()
    }

    #[tokio::test]
    async fn serves_health_png_svg_and_enforces_bearer_auth() {
        let (url, mock) = spawn_mock_runway(StatusCode::OK, sample_json()).await;
        let secret = "kindle-secret-token";
        let hash = format!("sha256:{}", hex::encode(Sha256::digest(secret.as_bytes())));
        let config = ServerConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            runway_url: url,
            runway_host: Some("localhost".to_owned()),
            runway_trusted_user_header: Some("X-Forwarded-User".to_owned()),
            runway_trusted_user: Some("kindle".to_owned()),
            auth: Some(TokenVerifier::from_sha256_spec(&hash).unwrap()),
            default_tz: chrono_tz::America::Los_Angeles,
            upstream_timeout: Duration::from_secs(5),
        };
        let app = build_router(config).unwrap();

        // /health is unauthenticated
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        // /dashboard.png rejects missing or wrong token
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/dashboard.png")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

        // /dashboard.png succeeds with valid Bearer token
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/dashboard.png?tz=America/New_York")
                    .header("authorization", format!("Bearer {secret}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.headers().get("content-type").unwrap(), "image/png");
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        assert!(body.starts_with(&[0x89, b'P', b'N', b'G']));

        // /dashboard.svg succeeds with valid Bearer token
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/dashboard.svg")
                    .header("authorization", format!("Bearer {secret}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        assert!(std::str::from_utf8(&body).unwrap().contains("Agent Runway"));

        // Invalid timezone returns 400
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/dashboard.png?tz=Mars/Olympus")
                    .header("authorization", format!("Bearer {secret}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

        // Unknown route returns 404
        let resp = app
            .oneshot(Request::builder().uri("/nope").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);

        mock.abort();
    }

    #[tokio::test]
    async fn returns_502_on_upstream_http_or_json_errors() {
        let (bad_status_url, m1) =
            spawn_mock_runway(StatusCode::INTERNAL_SERVER_ERROR, "oops".to_owned()).await;
        let app1 = build_router(ServerConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            runway_url: bad_status_url,
            runway_host: None,
            runway_trusted_user_header: None,
            runway_trusted_user: None,
            auth: None,
            default_tz: chrono_tz::UTC,
            upstream_timeout: Duration::from_secs(5),
        })
        .unwrap();
        let resp = app1
            .oneshot(
                Request::builder()
                    .uri("/dashboard.png")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_GATEWAY);
        m1.abort();

        let (bad_json_url, m2) = spawn_mock_runway(StatusCode::OK, "not json".to_owned()).await;
        let app2 = build_router(ServerConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            runway_url: bad_json_url,
            runway_host: None,
            runway_trusted_user_header: None,
            runway_trusted_user: None,
            auth: None,
            default_tz: chrono_tz::UTC,
            upstream_timeout: Duration::from_secs(5),
        })
        .unwrap();
        let resp = app2
            .oneshot(
                Request::builder()
                    .uri("/dashboard.svg")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_GATEWAY);
        m2.abort();

        // Unreachable upstream returns 502
        let app3 = build_router(ServerConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            runway_url: "http://127.0.0.1:1".to_owned(),
            runway_host: None,
            runway_trusted_user_header: None,
            runway_trusted_user: None,
            auth: None,
            default_tz: chrono_tz::UTC,
            upstream_timeout: Duration::from_secs(1),
        })
        .unwrap();
        let resp = app3
            .oneshot(
                Request::builder()
                    .uri("/dashboard.png")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_GATEWAY);
    }

    #[tokio::test]
    async fn server_rejects_svg_without_auth_and_invalid_tz() {
        let (url, mock) = spawn_mock_runway(StatusCode::OK, sample_json()).await;
        let secret = "s3cr3t";
        let hash = format!("sha256:{}", hex::encode(Sha256::digest(secret.as_bytes())));
        let app = build_router(ServerConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            runway_url: url,
            runway_host: None,
            runway_trusted_user_header: None,
            runway_trusted_user: None,
            auth: Some(TokenVerifier::from_sha256_spec(&hash).unwrap()),
            default_tz: chrono_tz::UTC,
            upstream_timeout: Duration::from_secs(5),
        })
        .unwrap();
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/dashboard.svg")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

        let resp = app
            .oneshot(
                Request::builder()
                    .uri("/dashboard.svg?tz=Bad/Zone")
                    .header("authorization", format!("Bearer {secret}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        mock.abort();
    }
}
