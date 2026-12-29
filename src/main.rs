#[cfg(feature = "server")]
use agent_runway_kindle_dashboard::{
    auth::TokenVerifier,
    server::{self, ServerConfig},
};
use agent_runway_kindle_dashboard::{
    model::Dashboard,
    portal::{self, PortalConfig},
    render::Renderer,
    setup_screen::{self, HotspotScreenConfig},
};
#[cfg(feature = "server")]
use anyhow::bail;
use anyhow::{Context, Result};
use chrono_tz::Tz;
use clap::{Parser, Subcommand};
use std::{fs, net::SocketAddr, path::PathBuf, time::Duration};

#[derive(Debug, Parser)]
#[command(
    name = "agent-runway-kindle-dashboard",
    version,
    about = "Render Agent Runway usage forecasts as 1072x1448 e-ink PNGs and run the Kindle setup portal"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run the HTTP server that fetches Agent Runway data and serves /dashboard.png
    #[cfg(feature = "server")]
    Serve {
        /// Address and port to listen on
        #[arg(long, env = "LISTEN", default_value = "127.0.0.1:7888")]
        listen: SocketAddr,

        /// Base URL of the upstream Agent Runway service
        #[arg(long, env = "RUNWAY_URL", default_value = "http://127.0.0.1:7869")]
        runway_url: String,

        /// Optional Host header override sent to Agent Runway
        #[arg(long, env = "RUNWAY_HOST")]
        runway_host: Option<String>,

        /// Optional trusted user header name expected by Agent Runway
        #[arg(long, env = "RUNWAY_TRUSTED_USER_HEADER")]
        runway_trusted_user_header: Option<String>,

        /// Optional trusted user header value sent to Agent Runway
        #[arg(long, env = "RUNWAY_TRUSTED_USER")]
        runway_trusted_user: Option<String>,

        /// SHA-256 hex digest (`sha256:<hex>`) of the required Bearer token
        #[arg(long, env = "AUTH_TOKEN_SHA256")]
        auth_token_sha256: Option<String>,

        /// Allow unauthenticated /dashboard.png requests (for loopback development only)
        #[arg(long, env = "ALLOW_UNAUTHENTICATED", default_value_t = false)]
        allow_unauthenticated: bool,

        /// Default IANA timezone for formatted timestamps and chart day ticks
        #[arg(long, env = "TIMEZONE", default_value = "UTC")]
        timezone: String,

        /// Upstream HTTP request timeout in seconds
        #[arg(long, env = "UPSTREAM_TIMEOUT_SECS", default_value_t = 10)]
        upstream_timeout_secs: u64,
    },

    /// Render a local /dashboard.json file directly to an 8-bit grayscale PNG
    Render {
        /// Path to a saved Agent Runway /dashboard.json file
        #[arg(long)]
        input: PathBuf,

        /// Output PNG file path
        #[arg(long)]
        output: PathBuf,

        /// IANA timezone for formatted timestamps and chart day ticks
        #[arg(long, env = "TIMEZONE", default_value = "UTC")]
        timezone: String,
    },

    /// Render a 1072x1448 e-ink Wi-Fi setup hotspot or status screen PNG
    SetupScreen {
        /// Output PNG file path
        #[arg(long)]
        output: PathBuf,

        /// Hotspot SSID to display and encode in the Wi-Fi QR code
        #[arg(long, default_value = "Kindle-Runway-Setup")]
        ssid: String,

        /// Hotspot WPA2 passphrase (empty for open network)
        #[arg(long, default_value = "")]
        password: String,

        /// Portal URL displayed and encoded in the second QR code
        #[arg(long, default_value = "http://192.168.4.1")]
        portal_url: String,

        /// Auto-close timeout displayed in the footer (seconds)
        #[arg(long, default_value_t = 300)]
        timeout_secs: u64,

        /// Optional inverted error banner shown at the top of the setup screen (e.g., wrong password)
        #[arg(long)]
        error_banner: Option<String>,

        /// Render a full-screen status message instead of the QR setup instructions
        #[arg(long)]
        status_title: Option<String>,

        /// Highlighted text (e.g. target SSID) shown on the status screen
        #[arg(long, default_value = "")]
        status_highlight: String,

        /// Detail line shown beneath the highlight on the status screen
        #[arg(long, default_value = "")]
        status_detail: String,
    },

    /// Run the local Wi-Fi setup captive portal HTTP server on the Kindle
    Portal {
        /// Address and port to listen on
        #[arg(long, default_value = "0.0.0.0:80")]
        listen: SocketAddr,

        /// Hotspot SSID displayed in the portal UI
        #[arg(long, default_value = "Kindle-Runway-Setup")]
        hotspot_ssid: String,

        /// Captive portal redirect target URL
        #[arg(long, default_value = "http://192.168.4.1/")]
        portal_url: String,

        /// Path to dumped `lipc-hash-prop -n com.lab126.wifid scanList` output
        #[arg(long)]
        scan_file: Option<PathBuf>,

        /// Path to dumped `lipc-hash-prop -n com.lab126.wifid profileData` output
        #[arg(long)]
        profiles_file: Option<PathBuf>,

        /// Optional JSON file describing the previous failed connection attempt
        #[arg(long)]
        error_file: Option<PathBuf>,

        /// File path where submitted credentials or cancel result JSON is written
        #[arg(long)]
        result_file: PathBuf,

        /// Maximum seconds before the portal automatically shuts down
        #[arg(long, default_value_t = 300)]
        timeout_secs: u64,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    run_cli(cli).await
}

async fn run_cli(cli: Cli) -> Result<()> {
    match cli.command {
        #[cfg(feature = "server")]
        Command::Serve {
            listen,
            runway_url,
            runway_host,
            runway_trusted_user_header,
            runway_trusted_user,
            auth_token_sha256,
            allow_unauthenticated,
            timezone,
            upstream_timeout_secs,
        } => {
            let default_tz = parse_tz(&timezone)?;
            let auth = match auth_token_sha256 {
                Some(spec) => Some(TokenVerifier::from_sha256_spec(&spec)?),
                None if allow_unauthenticated => None,
                None => bail!(
                    "AUTH_TOKEN_SHA256 (--auth-token-sha256) is required unless --allow-unauthenticated is set"
                ),
            };
            let config = ServerConfig {
                listen,
                runway_url,
                runway_host,
                runway_trusted_user_header,
                runway_trusted_user,
                auth,
                default_tz,
                upstream_timeout: Duration::from_secs(upstream_timeout_secs),
            };
            server::run(config).await
        }
        Command::Render {
            input,
            output,
            timezone,
        } => {
            let tz = parse_tz(&timezone)?;
            let raw = fs::read_to_string(&input)
                .with_context(|| format!("failed to read {}", input.display()))?;
            let dashboard: Dashboard = serde_json::from_str(&raw)
                .with_context(|| format!("failed to parse JSON in {}", input.display()))?;
            let bytes = Renderer::new().render_png(&dashboard, tz)?;
            fs::write(&output, bytes)
                .with_context(|| format!("failed to write {}", output.display()))?;
            Ok(())
        }
        Command::SetupScreen {
            output,
            ssid,
            password,
            portal_url,
            timeout_secs,
            error_banner,
            status_title,
            status_highlight,
            status_detail,
        } => run_setup_screen(
            &output,
            &HotspotScreenConfig {
                ssid,
                password,
                portal_url,
                timeout_secs,
                error_banner,
            },
            status_title.as_deref(),
            &status_highlight,
            &status_detail,
        ),
        Command::Portal {
            listen,
            hotspot_ssid,
            portal_url,
            scan_file,
            profiles_file,
            error_file,
            result_file,
            timeout_secs,
        } => {
            portal::run(PortalConfig {
                listen,
                hotspot_ssid,
                portal_url,
                scan_file,
                profiles_file,
                error_file,
                result_file,
                timeout: Duration::from_secs(timeout_secs),
            })
            .await
        }
    }
}

fn run_setup_screen(
    output: &std::path::Path,
    hotspot: &HotspotScreenConfig,
    status_title: Option<&str>,
    status_highlight: &str,
    status_detail: &str,
) -> Result<()> {
    let renderer = Renderer::new();
    let bytes = if let Some(title) = status_title {
        setup_screen::render_status_png(&renderer, title, status_highlight, status_detail)?
    } else {
        setup_screen::render_hotspot_png(&renderer, hotspot)?
    };
    fs::write(output, bytes).with_context(|| format!("failed to write {}", output.display()))?;
    Ok(())
}

fn parse_tz(raw: &str) -> Result<Tz> {
    raw.parse::<Tz>()
        .map_err(|_| anyhow::anyhow!("unknown IANA timezone: {raw}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::tempdir;

    #[tokio::test]
    async fn render_subcommand_writes_png_file() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("dashboard.json");
        let output = dir.path().join("out.png");
        fs::write(
            &input,
            json!({ "generated_at": "2026-12-28T22:48:00Z", "providers": [] }).to_string(),
        )
        .unwrap();

        let cli = Cli::try_parse_from([
            "agent-runway-kindle-dashboard",
            "render",
            "--input",
            input.to_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
            "--timezone",
            "America/Los_Angeles",
        ])
        .unwrap();
        run_cli(cli).await.unwrap();

        let bytes = fs::read(&output).unwrap();
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
    }

    #[tokio::test]
    async fn setup_screen_subcommand_writes_hotspot_and_status_pngs() {
        let dir = tempdir().unwrap();
        let hotspot_out = dir.path().join("hotspot.png");
        let status_out = dir.path().join("status.png");

        let cli = Cli::try_parse_from([
            "agent-runway-kindle-dashboard",
            "setup-screen",
            "--output",
            hotspot_out.to_str().unwrap(),
            "--ssid",
            "Kindle-Runway-Setup",
            "--password",
            "testpass42",
        ])
        .unwrap();
        run_cli(cli).await.unwrap();
        assert!(
            fs::read(&hotspot_out)
                .unwrap()
                .starts_with(&[0x89, b'P', b'N', b'G'])
        );

        let status_cli = Cli::try_parse_from([
            "agent-runway-kindle-dashboard",
            "setup-screen",
            "--output",
            status_out.to_str().unwrap(),
            "--status-title",
            "Connecting to Wi-Fi",
            "--status-highlight",
            "Studio-WiFi",
            "--status-detail",
            "Refreshing dashboard",
        ])
        .unwrap();
        run_cli(status_cli).await.unwrap();
        assert!(
            fs::read(&status_out)
                .unwrap()
                .starts_with(&[0x89, b'P', b'N', b'G'])
        );
    }

    #[tokio::test]
    async fn portal_subcommand_starts_and_exits_on_zero_timeout() {
        let dir = tempdir().unwrap();
        let result_file = dir.path().join("result.json");
        let cli = Cli::try_parse_from([
            "agent-runway-kindle-dashboard",
            "portal",
            "--listen",
            "127.0.0.1:0",
            "--result-file",
            result_file.to_str().unwrap(),
            "--timeout-secs",
            "0",
        ])
        .unwrap();
        run_cli(cli).await.unwrap();
    }

    #[cfg(feature = "server")]
    #[tokio::test]
    async fn serve_subcommand_refuses_to_start_without_auth_unless_opted_out() {
        let cli = Cli::try_parse_from(["agent-runway-kindle-dashboard", "serve"]).unwrap();
        let err = run_cli(cli).await.unwrap_err();
        assert!(err.to_string().contains("AUTH_TOKEN_SHA256"));

        let bad_hash_cli = Cli::try_parse_from([
            "agent-runway-kindle-dashboard",
            "serve",
            "--auth-token-sha256",
            "not-hex",
        ])
        .unwrap();
        assert!(run_cli(bad_hash_cli).await.is_err());
    }

    #[tokio::test]
    async fn render_subcommand_reports_missing_input_file() {
        let dir = tempdir().unwrap();
        let cli = Cli::try_parse_from([
            "agent-runway-kindle-dashboard",
            "render",
            "--input",
            dir.path().join("missing.json").to_str().unwrap(),
            "--output",
            dir.path().join("out.png").to_str().unwrap(),
        ])
        .unwrap();
        assert!(run_cli(cli).await.is_err());
    }

    #[test]
    fn parse_tz_rejects_unknown_zone() {
        assert!(parse_tz("UTC").is_ok());
        assert!(parse_tz("Not/A_Zone").is_err());
    }
}
