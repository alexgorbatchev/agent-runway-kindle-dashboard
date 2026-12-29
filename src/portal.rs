use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::sync::Notify;

const PORTAL_HTML: &str = include_str!("../web/dist/index.html");
const PORTAL_JS: &str = include_str!("../web/dist/app.js");
const PORTAL_CSS: &str = include_str!("../web/dist/app.css");
const PORTAL_CSP: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; script-src 'self'";

/// Configuration for the local Kindle Wi-Fi setup captive portal HTTP server.
#[derive(Debug, Clone)]
pub struct PortalConfig {
    pub listen: SocketAddr,
    pub hotspot_ssid: String,
    pub portal_url: String,
    pub scan_file: Option<PathBuf>,
    pub profiles_file: Option<PathBuf>,
    pub error_file: Option<PathBuf>,
    pub result_file: PathBuf,
    pub timeout: Duration,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LastConnectionError {
    pub ssid: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScannedNetwork {
    pub ssid: String,
    pub signal: i32,
    pub signal_max: i32,
    pub secured: bool,
    pub known: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PortalStatus {
    pub hotspot_ssid: String,
    pub portal_url: String,
    pub timeout_secs: u64,
    pub networks: Vec<ScannedNetwork>,
    pub saved_networks: Vec<String>,
    pub last_error: Option<LastConnectionError>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
    pub ssid: String,
    #[serde(default)]
    pub password: String,
    #[serde(default = "default_true")]
    pub secured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PortalResult {
    Connect {
        ssid: String,
        password: String,
        secured: bool,
    },
    Cancel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ActionResponse {
    ok: bool,
    message: String,
}

#[derive(Clone)]
struct PortalState {
    status: PortalStatus,
    portal_url: String,
    result_file: PathBuf,
    shutdown: Arc<Notify>,
}

const fn default_true() -> bool {
    true
}

/// Parses `lipc-hash-prop -n com.lab126.wifid scanList` text output into unique networks sorted by signal strength.
#[must_use]
pub fn parse_scan_list(raw: &str) -> Vec<ScannedNetwork> {
    let entries = parse_lipc_hash_blocks(raw);
    let mut best_by_ssid: BTreeMap<String, ScannedNetwork> = BTreeMap::new();

    for map in entries {
        let Some(ssid) = map.get("essid").map(|s| s.trim()).filter(|s| !s.is_empty()) else {
            continue;
        };
        let signal = map
            .get("signal")
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(0);
        let signal_max = map
            .get("signal_max")
            .and_then(|v| v.parse::<i32>().ok())
            .filter(|&v| v > 0)
            .unwrap_or(5);
        let secured = map
            .get("secured")
            .is_some_and(|v| v.eq_ignore_ascii_case("yes") || v.eq_ignore_ascii_case("true"));
        let known = map
            .get("known")
            .is_some_and(|v| v.eq_ignore_ascii_case("yes") || v.eq_ignore_ascii_case("true"));

        let candidate = ScannedNetwork {
            ssid: ssid.to_owned(),
            signal,
            signal_max,
            secured,
            known,
        };
        match best_by_ssid.get(ssid) {
            Some(existing) if existing.signal >= candidate.signal => {}
            _ => {
                best_by_ssid.insert(ssid.to_owned(), candidate);
            }
        }
    }

    let mut networks: Vec<ScannedNetwork> = best_by_ssid.into_values().collect();
    networks.sort_by(|a, b| {
        b.signal
            .cmp(&a.signal)
            .then_with(|| b.known.cmp(&a.known))
            .then_with(|| a.ssid.to_lowercase().cmp(&b.ssid.to_lowercase()))
    });
    networks
}

/// Parses `lipc-hash-prop -n com.lab126.wifid profileData` output into unique saved SSID names.
/// Never reads or exposes password fields.
#[must_use]
pub fn parse_saved_profiles(raw: &str) -> Vec<String> {
    let entries = parse_lipc_hash_blocks(raw);
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    for map in entries {
        if let Some(ssid) = map.get("essid").map(|s| s.trim()).filter(|s| !s.is_empty())
            && seen.insert(ssid.to_owned())
        {
            names.push(ssid.to_owned());
        }
    }
    names
}

fn parse_lipc_hash_blocks(raw: &str) -> Vec<HashMap<String, String>> {
    let mut blocks = Vec::new();
    let mut current: Option<HashMap<String, String>> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("Hash Index:") {
            if let Some(map) = current.take() {
                blocks.push(map);
            }
            current = Some(HashMap::new());
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim();
        // Never retain secret fields even if present in raw input.
        if key.eq_ignore_ascii_case("psk") || key.eq_ignore_ascii_case("password") {
            continue;
        }
        let cleaned = clean_lipc_value(val.trim());
        current
            .get_or_insert_with(HashMap::new)
            .insert(key.to_owned(), cleaned);
    }

    if let Some(map) = current {
        blocks.push(map);
    }
    blocks
}

fn clean_lipc_value(raw: &str) -> String {
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        raw[1..raw.len() - 1].to_owned()
    } else if raw.len() >= 2 && raw.starts_with('(') && raw.ends_with(')') {
        raw[1..raw.len() - 1].trim().to_owned()
    } else {
        raw.to_owned()
    }
}

/// Validates submitted Wi-Fi credentials before saving them to the handoff file.
pub fn validate_connect_request(
    req: &ConnectRequest,
) -> std::result::Result<(String, String, bool), String> {
    let ssid = req.ssid.trim();
    if ssid.is_empty() {
        return Err("Enter or select a Wi-Fi network name.".to_owned());
    }
    if ssid.len() > 32 {
        return Err("Wi-Fi network names must be 32 bytes or fewer.".to_owned());
    }
    if ssid.chars().any(char::is_control) {
        return Err("Wi-Fi network names cannot contain control characters.".to_owned());
    }

    let password = if req.secured {
        if req.password.chars().any(char::is_control) {
            return Err("Wi-Fi passwords cannot contain control characters.".to_owned());
        }
        if !req.password.is_empty() && (req.password.len() < 8 || req.password.len() > 63) {
            return Err("WPA2 passwords must be between 8 and 63 characters.".to_owned());
        }
        req.password.clone()
    } else {
        String::new()
    };

    Ok((ssid.to_owned(), password, req.secured))
}

/// Builds the Axum router for the captive portal HTTP server.
pub fn build_router(config: &PortalConfig, shutdown: Arc<Notify>) -> Router {
    let networks = config
        .scan_file
        .as_deref()
        .and_then(|path| fs::read_to_string(path).ok())
        .map(|raw| parse_scan_list(&raw))
        .unwrap_or_default();

    let saved_networks = config
        .profiles_file
        .as_deref()
        .and_then(|path| fs::read_to_string(path).ok())
        .map(|raw| parse_saved_profiles(&raw))
        .unwrap_or_default();

    let last_error = config
        .error_file
        .as_deref()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|raw| serde_json::from_str::<LastConnectionError>(&raw).ok())
        .filter(|err| !err.ssid.trim().is_empty() && !err.message.trim().is_empty());

    let state = PortalState {
        status: PortalStatus {
            hotspot_ssid: config.hotspot_ssid.clone(),
            portal_url: config.portal_url.clone(),
            timeout_secs: config.timeout.as_secs(),
            networks,
            saved_networks,
            last_error,
        },
        portal_url: config.portal_url.clone(),
        result_file: config.result_file.clone(),
        shutdown,
    };

    Router::new()
        .route("/", get(index_handler))
        .route("/app.js", get(js_handler))
        .route("/app.css", get(css_handler))
        .route("/api/status", get(status_handler))
        .route("/api/connect", post(connect_handler))
        .route("/api/cancel", post(cancel_handler))
        .route("/hotspot-detect.html", get(captive_redirect))
        .route("/library/test/success.html", get(captive_redirect))
        .route("/generate_204", get(captive_redirect))
        .route("/gen_204", get(captive_redirect))
        .route("/connecttest.txt", get(captive_redirect))
        .route("/ncsi.txt", get(captive_redirect))
        .route("/canonical.html", get(captive_redirect))
        .route("/success.txt", get(captive_redirect))
        .route("/redirect", get(captive_redirect))
        .fallback(get(captive_redirect))
        .with_state(state)
}

/// Runs the local captive portal HTTP server until submission, cancellation, timeout, or signal.
pub async fn run(config: PortalConfig) -> Result<()> {
    let shutdown = Arc::new(Notify::new());
    let router = build_router(&config, Arc::clone(&shutdown));

    let listener = tokio::net::TcpListener::bind(config.listen)
        .await
        .with_context(|| format!("failed to bind portal on {}", config.listen))?;

    let timeout = config.timeout;
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            tokio::select! {
                () = shutdown.notified() => {
                    // Brief pause so the HTTP response finishes flushing to the phone browser.
                    tokio::time::sleep(Duration::from_millis(600)).await;
                }
                () = tokio::time::sleep(timeout) => {}
                _ = tokio::signal::ctrl_c() => {}
            }
        })
        .await
        .context("portal HTTP server exited with error")
}

async fn index_handler() -> Response {
    let mut response = (StatusCode::OK, PORTAL_HTML).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, max-age=0"),
    );
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(PORTAL_CSP),
    );
    response
}

async fn js_handler() -> Response {
    let mut response = (StatusCode::OK, PORTAL_JS).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/javascript; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, max-age=0"),
    );
    response
}

async fn css_handler() -> Response {
    let mut response = (StatusCode::OK, PORTAL_CSS).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/css; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, max-age=0"),
    );
    response
}

async fn status_handler(State(state): State<PortalState>) -> Response {
    let mut response = Json(state.status).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, max-age=0"),
    );
    response
}

async fn connect_handler(
    State(state): State<PortalState>,
    Json(req): Json<ConnectRequest>,
) -> Response {
    let (ssid, password, secured) = match validate_connect_request(&req) {
        Ok(valid) => valid,
        Err(message) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(ActionResponse { ok: false, message }),
            )
                .into_response();
        }
    };

    let result = PortalResult::Connect {
        ssid: ssid.clone(),
        password,
        secured,
    };
    if let Err(err) = write_result_file(&state.result_file, &result) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ActionResponse {
                ok: false,
                message: format!("Failed to persist setup result: {err}"),
            }),
        )
            .into_response();
    }

    state.shutdown.notify_one();
    (
        StatusCode::OK,
        Json(ActionResponse {
            ok: true,
            message: format!(
                "Saved credentials for {ssid}. Closing setup hotspot and reconnecting now."
            ),
        }),
    )
        .into_response()
}

async fn cancel_handler(State(state): State<PortalState>) -> Response {
    if let Err(err) = write_result_file(&state.result_file, &PortalResult::Cancel) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ActionResponse {
                ok: false,
                message: format!("Failed to record cancel action: {err}"),
            }),
        )
            .into_response();
    }

    state.shutdown.notify_one();
    (
        StatusCode::OK,
        Json(ActionResponse {
            ok: true,
            message: "Setup cancelled. Returning Kindle to normal Wi-Fi mode.".to_owned(),
        }),
    )
        .into_response()
}

async fn captive_redirect(State(state): State<PortalState>) -> Redirect {
    Redirect::temporary(&state.portal_url)
}

fn write_result_file(path: &Path, result: &PortalResult) -> Result<()> {
    let payload = serde_json::to_vec(result).context("failed to serialize portal result")?;
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, payload).with_context(|| format!("failed to write {}", tmp.display()))?;
    restrict_permissions(&tmp)?;
    fs::rename(&tmp, path).with_context(|| format!("failed to rename into {}", path.display()))?;
    Ok(())
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .with_context(|| format!("failed to chmod {}", path.display()))
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tempfile::tempdir;
    use tower::ServiceExt;

    #[test]
    fn parses_scan_list_deduplicates_and_sorts_by_signal() {
        let raw = r#"
Hash Index: 0
	bssid = "aa:bb:cc:dd:ee:01"
	essid = "Office-WiFi"
	secured = "yes"
	known = "no"
	signal = (3)
	signal_max = (5)
Hash Index: 1
	bssid = "aa:bb:cc:dd:ee:02"
	essid = "Office-WiFi"
	secured = "yes"
	known = "no"
	signal = (5)
	signal_max = (5)
Hash Index: 2
	bssid = "aa:bb:cc:dd:ee:03"
	essid = ""
	secured = "no"
	known = "no"
	signal = (5)
	signal_max = (5)
Hash Index: 3
	bssid = "aa:bb:cc:dd:ee:04"
	essid = "Cafe-Open"
	secured = "no"
	known = "yes"
	signal = (4)
	signal_max = (5)
"#;
        let nets = parse_scan_list(raw);
        assert_eq!(nets.len(), 2);
        assert_eq!(nets[0].ssid, "Office-WiFi");
        assert_eq!(nets[0].signal, 5);
        assert!(nets[0].secured);
        assert_eq!(nets[1].ssid, "Cafe-Open");
        assert!(!nets[1].secured);
        assert!(nets[1].known);
    }

    #[test]
    fn parses_saved_profiles_without_retaining_passwords() {
        let raw = r#"
Hash Index: 0
	essid = "Home-Net"
	psk = "supersecret"
Hash Index: 1
	essid = "Home-Net"
	psk = "duplicate"
Hash Index: 2
	essid = "Studio-5G"
	psk = "anothersecret"
"#;
        let profiles = parse_saved_profiles(raw);
        assert_eq!(profiles, vec!["Home-Net", "Studio-5G"]);
    }

    #[test]
    fn validates_connect_requests_strictly() {
        assert!(
            validate_connect_request(&ConnectRequest {
                ssid: "   ".to_owned(),
                password: "password123".to_owned(),
                secured: true,
            })
            .is_err()
        );
        assert!(
            validate_connect_request(&ConnectRequest {
                ssid: "Bad\nSSID".to_owned(),
                password: "password123".to_owned(),
                secured: true,
            })
            .is_err()
        );
        assert!(
            validate_connect_request(&ConnectRequest {
                ssid: "GoodNet".to_owned(),
                password: "short".to_owned(),
                secured: true,
            })
            .is_err()
        );
        assert!(
            validate_connect_request(&ConnectRequest {
                ssid: "GoodNet".to_owned(),
                password: "validpassword".to_owned(),
                secured: true,
            })
            .is_ok()
        );
        assert_eq!(
            validate_connect_request(&ConnectRequest {
                ssid: "OpenNet".to_owned(),
                password: "ignored".to_owned(),
                secured: false,
            })
            .unwrap(),
            ("OpenNet".to_owned(), String::new(), false)
        );
    }

    fn sample_portal_config(dir: &Path) -> (PortalConfig, PathBuf) {
        let scan_file = dir.join("scan.txt");
        let profiles_file = dir.join("profiles.txt");
        let error_file = dir.join("error.json");
        let result_file = dir.join("result.json");
        fs::write(
            &scan_file,
            "Hash Index: 0\n\tessid = \"Studio-WiFi\"\n\tsecured = \"yes\"\n\tknown = \"no\"\n\tsignal = (5)\n\tsignal_max = (5)\n",
        )
        .unwrap();
        fs::write(
            &profiles_file,
            "Hash Index: 0\n\tessid = \"Home-WiFi\"\n\tpsk = \"secret\"\n",
        )
        .unwrap();
        fs::write(
            &error_file,
            r#"{"ssid":"Studio-WiFi","message":"Check the Wi-Fi password and try again."}"#,
        )
        .unwrap();
        let config = PortalConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            hotspot_ssid: "Kindle-Runway-Setup".to_owned(),
            portal_url: "http://192.168.4.1/".to_owned(),
            scan_file: Some(scan_file),
            profiles_file: Some(profiles_file),
            error_file: Some(error_file),
            result_file: result_file.clone(),
            timeout: Duration::from_secs(300),
        };
        (config, result_file)
    }

    #[tokio::test]
    async fn portal_router_serves_assets_status_and_captive_redirects() {
        let dir = tempdir().unwrap();
        let (config, _result_file) = sample_portal_config(dir.path());
        let app = build_router(&config, Arc::new(Notify::new()));

        let res = app
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert!(res.headers().contains_key(header::CONTENT_SECURITY_POLICY));

        let js_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/app.js")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(js_res.status(), StatusCode::OK);
        let css_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/app.css")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(css_res.status(), StatusCode::OK);

        let probe_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/hotspot-detect.html")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(probe_res.status(), StatusCode::TEMPORARY_REDIRECT);
        assert_eq!(
            probe_res.headers().get(header::LOCATION).unwrap(),
            "http://192.168.4.1/"
        );

        let status_res = app
            .oneshot(
                Request::builder()
                    .uri("/api/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(status_res.status(), StatusCode::OK);
        let body = status_res.into_body().collect().await.unwrap().to_bytes();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["networks"][0]["ssid"], "Studio-WiFi");
        assert_eq!(json["savedNetworks"][0], "Home-WiFi");
        assert_eq!(json["lastError"]["ssid"], "Studio-WiFi");
    }

    #[tokio::test]
    async fn portal_router_saves_connect_and_cancel_results() {
        let dir = tempdir().unwrap();
        let (config, result_file) = sample_portal_config(dir.path());
        let app = build_router(&config, Arc::new(Notify::new()));

        let bad_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/connect")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"ssid":"","password":"","secured":true}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_res.status(), StatusCode::BAD_REQUEST);

        let ok_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/connect")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"ssid":"Studio-WiFi","password":"correcthorse","secured":true}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_res.status(), StatusCode::OK);
        let saved: PortalResult =
            serde_json::from_str(&fs::read_to_string(&result_file).unwrap()).unwrap();
        assert_eq!(
            saved,
            PortalResult::Connect {
                ssid: "Studio-WiFi".to_owned(),
                password: "correcthorse".to_owned(),
                secured: true,
            }
        );

        // Cancel writes cancel action
        let cancel_res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/cancel")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cancel_res.status(), StatusCode::OK);
        let cancelled: PortalResult =
            serde_json::from_str(&fs::read_to_string(&result_file).unwrap()).unwrap();
        assert_eq!(cancelled, PortalResult::Cancel);
    }

    #[tokio::test]
    async fn portal_run_shuts_down_on_timeout_and_handlers_report_write_errors() {
        let dir = tempdir().unwrap();
        let bad_result = dir.path().join("missing-dir").join("result.json");
        let config = PortalConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            hotspot_ssid: "Kindle-Runway-Setup".to_owned(),
            portal_url: "http://192.168.4.1/".to_owned(),
            scan_file: None,
            profiles_file: None,
            error_file: None,
            result_file: bad_result,
            timeout: Duration::from_millis(20),
        };
        let app = build_router(&config, Arc::new(Notify::new()));
        let err_connect = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/connect")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"ssid":"Studio-WiFi","password":"correcthorse","secured":true}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(err_connect.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let err_cancel = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/cancel")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(err_cancel.status(), StatusCode::INTERNAL_SERVER_ERROR);

        // Real server startup + timeout graceful shutdown
        run(config).await.unwrap();
    }
}
